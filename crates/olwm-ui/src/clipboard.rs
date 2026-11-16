//! Área de transferência (copiar e colar entre apps), pelo protocolo `wl_data_device`
//! do Wayland.
//!
//! - Copiar: o app chama `ui.copy(texto)`. A janela avisa o olwm que tem um texto
//!   para oferecer e o entrega quando outro app pedir (cada entrega numa thread: um
//!   app lento do outro lado não trava a janela).
//! - Colar: o app chama `ui.request_paste()`. O texto chega em `Input::pasted` num
//!   quadro seguinte (a leitura também é numa thread).
//! - Dentro do mesmo app o texto copiado é usado direto, sem passar pelo olwm.

use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::sync::mpsc;

use smithay_client_toolkit::data_device_manager::{
    DataDeviceManagerState, WritePipe, data_device::DataDevice, data_source::CopyPasteSource,
};
use wayland_client::{
    QueueHandle,
    globals::GlobalList,
    protocol::{wl_data_source::WlDataSource, wl_seat::WlSeat},
};

use crate::window::Runner;

/// Os formatos de texto que oferecemos e aceitamos, do preferido ao último.
const TEXT_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

pub(crate) struct Clipboard {
    /// `None` se o servidor não tem área de transferência.
    manager: Option<DataDeviceManagerState>,
    device: Option<DataDevice>,
    /// O que oferecemos agora (enquanto a área de transferência for nossa).
    source: Option<CopyPasteSource>,
    own_text: Option<String>,
    /// Textos colados que chegaram das threads de leitura.
    pasted_sender: mpsc::Sender<String>,
    pub(crate) pasted: mpsc::Receiver<String>,
}

impl Clipboard {
    pub(crate) fn new(globals: &GlobalList, qh: &QueueHandle<Runner>) -> Clipboard {
        let (pasted_sender, pasted) = mpsc::channel();
        Clipboard {
            manager: DataDeviceManagerState::bind(globals, qh).ok(),
            device: None,
            source: None,
            own_text: None,
            pasted_sender,
            pasted,
        }
    }

    /// O teclado e o mouse chegaram: pega o "aparelho" de copiar e colar deste seat.
    pub(crate) fn add_seat(&mut self, qh: &QueueHandle<Runner>, seat: &WlSeat) {
        if self.device.is_none()
            && let Some(manager) = &self.manager
        {
            self.device = Some(manager.get_data_device(qh, seat));
        }
    }

    /// Oferece `text` aos outros apps. `serial` é o do último evento de teclado ou
    /// mouse (o Wayland só aceita copiar em resposta a uma ação do usuário).
    pub(crate) fn copy(&mut self, qh: &QueueHandle<Runner>, text: String, serial: u32) {
        let (Some(manager), Some(device)) = (&self.manager, &self.device) else {
            self.own_text = Some(text);
            return;
        };
        let source = manager.create_copy_paste_source(qh, TEXT_TYPES);
        source.set_selection(device, serial);
        self.source = Some(source);
        self.own_text = Some(text);
    }

    /// Outro app pediu o texto que copiamos: escreve numa thread.
    pub(crate) fn send(&self, pipe: WritePipe) {
        let Some(text) = self.own_text.clone() else {
            return;
        };
        let mut file = std::fs::File::from(OwnedFd::from(pipe));
        std::thread::spawn(move || {
            let _ = file.write_all(text.as_bytes());
        });
    }

    /// Outro app copiou algo: o nosso texto não vale mais.
    pub(crate) fn cancelled(&mut self, source: &WlDataSource) {
        let ours = self.source.as_ref().is_some_and(|s| s.inner() == source);
        if ours {
            self.source = None;
            self.own_text = None;
        }
    }

    /// Pede o texto da área de transferência. Chega por `pasted` (e `wake` acorda a
    /// janela quando a thread terminar de ler).
    pub(crate) fn paste(&self, wake: impl Fn() + Send + 'static) {
        if let Some(text) = &self.own_text {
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
                .find(|wanted| types.iter().any(|t| t == *wanted))
                .map(|t| t.to_string())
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
                let _ = sender.send(String::from_utf8_lossy(&bytes).into_owned());
                wake();
            }
        });
    }
}
