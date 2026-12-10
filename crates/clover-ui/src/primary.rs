//! A seleção do botão do meio (a "seleção primária" do Linux), pelo protocolo
//! `zwp_primary_selection_device_manager_v1`: o texto selecionado num app fica
//! disponível para colar com o clique do meio em outro, sem Ctrl+C. É separada da área
//! de transferência comum (`clipboard.rs`), que continua com o Ctrl+C / Ctrl+V.
//!
//! - Publicar: o app chama `ui.set_primary(texto)` quando a seleção muda.
//! - Colar: o app chama `ui.request_primary_paste()` no clique do meio; o texto chega
//!   em `Input::primary_pasted` num quadro seguinte (lido numa thread).
//! - Desligada com `general.primary_selection = false` (a janela confere).

use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::sync::mpsc;

use smithay_client_toolkit::data_device_manager::WritePipe;
use smithay_client_toolkit::primary_selection::{
    PrimarySelectionManagerState, device::PrimarySelectionDevice, selection::PrimarySelectionSource,
};
use wayland_client::{
    QueueHandle,
    globals::GlobalList,
    protocol::wl_seat::WlSeat,
};
use smithay_client_toolkit::reexports::protocols::wp::primary_selection::zv1::client::zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1;

use crate::window::Runner;

/// Os formatos de texto, do preferido ao último (os mesmos da área de transferência).
const TEXT_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

pub(crate) struct Primary {
    /// `None` se o servidor não tem o protocolo (ou ele está desligado no clover).
    manager: Option<PrimarySelectionManagerState>,
    device: Option<PrimarySelectionDevice>,
    /// O que publicamos agora (enquanto a seleção for nossa).
    source: Option<PrimarySelectionSource>,
    own: Option<String>,
    pasted_sender: mpsc::Sender<String>,
    pub(crate) pasted: mpsc::Receiver<String>,
}

impl Primary {
    pub(crate) fn new(globals: &GlobalList, qh: &QueueHandle<Runner>) -> Primary {
        let (pasted_sender, pasted) = mpsc::channel();
        Primary {
            manager: PrimarySelectionManagerState::bind(globals, qh).ok(),
            device: None,
            source: None,
            own: None,
            pasted_sender,
            pasted,
        }
    }

    /// O teclado e o mouse chegaram: pega o "aparelho" da seleção deste seat.
    pub(crate) fn add_seat(&mut self, qh: &QueueHandle<Runner>, seat: &WlSeat) {
        if self.device.is_none()
            && let Some(manager) = &self.manager
        {
            self.device = Some(manager.get_selection_device(qh, seat));
        }
    }

    /// Publica `text` como a seleção. `serial`: o do último evento do usuário.
    pub(crate) fn set(&mut self, qh: &QueueHandle<Runner>, text: String, serial: u32) {
        if text.is_empty() {
            return;
        }
        if let (Some(manager), Some(device)) = (&self.manager, &self.device) {
            let source = manager.create_selection_source(qh, TEXT_TYPES);
            source.set_selection(device, serial);
            self.source = Some(source);
        }
        self.own = Some(text);
    }

    /// Outro app pediu a nossa seleção: escreve numa thread (um app lento do outro
    /// lado não trava a janela).
    pub(crate) fn send(&self, pipe: WritePipe) {
        let Some(text) = self.own.clone() else {
            return;
        };
        let mut file = std::fs::File::from(OwnedFd::from(pipe));
        std::thread::spawn(move || {
            let _ = file.write_all(text.as_bytes());
        });
    }

    /// Outro app selecionou algo: a nossa seleção não vale mais.
    pub(crate) fn cancelled(&mut self, source: &ZwpPrimarySelectionSourceV1) {
        let ours = self.source.as_ref().is_some_and(|s| s.inner() == source);
        if ours {
            self.source = None;
            self.own = None;
        }
    }

    /// Pede a seleção atual. Chega por `pasted` (e `wake` acorda a janela).
    pub(crate) fn paste(&self, wake: impl Fn() + Send + 'static) {
        // Selecionado aqui mesmo: sem passar pelo clover.
        if let Some(text) = &self.own {
            let _ = self.pasted_sender.send(text.clone());
            wake();
            return;
        }
        let Some(offer) = self.device.as_ref().and_then(|d| d.data().selection_offer()) else {
            return;
        };
        let chosen = offer.with_mime_types(|types| {
            TEXT_TYPES
                .iter()
                .find(|mime| types.iter().any(|t| t == *mime))
                .map(|mime| mime.to_string())
        });
        let Some(mime) = chosen else {
            return;
        };
        let Ok(pipe) = offer.receive(mime) else {
            return;
        };
        let mut file = std::fs::File::from(OwnedFd::from(pipe));
        let sender = self.pasted_sender.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if file.read_to_end(&mut bytes).is_ok() {
                let _ = sender.send(String::from_utf8_lossy(&bytes).to_string());
                wake();
            }
        });
    }
}
