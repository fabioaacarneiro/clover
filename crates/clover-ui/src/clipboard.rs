//! Área de transferência (copiar e colar entre apps), pelo protocolo `wl_data_device`
//! do Wayland.
//!
//! - Copiar: o app chama `ui.copy(texto)` ou `ui.copy_files(...)`. A janela avisa o
//!   clover dos formatos que tem para oferecer e entrega o conteúdo quando outro app
//!   pedir (cada entrega numa thread: um app lento do outro lado não trava a janela).
//! - Colar: o app chama `ui.request_paste()` (texto) ou `ui.request_paste_files()`.
//!   O conteúdo chega em `Input::pasted` / `Input::pasted_files` num quadro seguinte
//!   (a leitura também é numa thread).
//! - Dentro do mesmo app o que foi copiado é usado direto, sem passar pelo clover.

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

use crate::file_list::{FileList, GNOME_COPIED_FILES, URI_LIST};
use crate::window::Runner;

/// Os formatos de texto que oferecemos e aceitamos, do preferido ao último.
const TEXT_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];
/// Os formatos de lista de arquivos que aceitamos, do preferido ao último.
const FILE_TYPES: [&str; 2] = [GNOME_COPIED_FILES, URI_LIST];

/// O que o app pediu para copiar neste quadro.
#[derive(Clone, Debug)]
pub enum CopyRequest {
    Text(String),
    Files(FileList),
}

/// O que o app pediu para colar neste quadro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteRequest {
    Text,
    Files,
}

/// O que chegou de uma colagem.
pub(crate) enum Pasted {
    Text(String),
    Files(FileList),
}

/// Cada formato oferecido e os bytes dele.
type Offers = Vec<(String, Vec<u8>)>;

pub(crate) struct Clipboard {
    /// `None` se o servidor não tem área de transferência.
    pub(crate) manager: Option<DataDeviceManagerState>,
    pub(crate) device: Option<DataDevice>,
    /// O que oferecemos agora (enquanto a área de transferência for nossa).
    source: Option<CopyPasteSource>,
    own: Option<Offers>,
    /// O que foi colado, vindo das threads de leitura.
    pasted_sender: mpsc::Sender<Pasted>,
    pub(crate) pasted: mpsc::Receiver<Pasted>,
    /// Arrastar e soltar entre apps (`dnd.rs`).
    pub(crate) dnd: crate::dnd::Dnd,
}

impl Clipboard {
    pub(crate) fn new(globals: &GlobalList, qh: &QueueHandle<Runner>) -> Clipboard {
        let (pasted_sender, pasted) = mpsc::channel();
        Clipboard {
            manager: DataDeviceManagerState::bind(globals, qh).ok(),
            device: None,
            source: None,
            own: None,
            pasted_sender,
            pasted,
            dnd: crate::dnd::Dnd::new(),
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

    /// Oferece o pedido aos outros apps. `serial` é o do último evento de teclado ou
    /// mouse (o Wayland só aceita copiar em resposta a uma ação do usuário).
    pub(crate) fn copy(&mut self, qh: &QueueHandle<Runner>, request: CopyRequest, serial: u32) {
        let offers: Offers = match request {
            CopyRequest::Text(text) => TEXT_TYPES
                .iter()
                .map(|mime| (mime.to_string(), text.clone().into_bytes()))
                .collect(),
            CopyRequest::Files(list) => list.offers(),
        };
        if let (Some(manager), Some(device)) = (&self.manager, &self.device) {
            let mimes: Vec<String> = offers.iter().map(|(mime, _)| mime.clone()).collect();
            let source = manager.create_copy_paste_source(qh, mimes);
            source.set_selection(device, serial);
            self.source = Some(source);
        }
        self.own = Some(offers);
    }

    /// Outro app pediu o que copiamos, no formato `mime`: escreve numa thread.
    pub(crate) fn send(&self, mime: &str, pipe: WritePipe) {
        let Some(bytes) = self.own_bytes(mime) else {
            return;
        };
        let mut file = std::fs::File::from(OwnedFd::from(pipe));
        std::thread::spawn(move || {
            let _ = file.write_all(&bytes);
        });
    }

    fn own_bytes(&self, mime: &str) -> Option<Vec<u8>> {
        let offers = self.own.as_ref()?;
        offers
            .iter()
            .find(|(m, _)| m == mime)
            .map(|(_, bytes)| bytes.clone())
    }

    /// Outro app copiou algo: o nosso conteúdo não vale mais.
    pub(crate) fn cancelled(&mut self, source: &WlDataSource) {
        let ours = self.source.as_ref().is_some_and(|s| s.inner() == source);
        if ours {
            self.source = None;
            self.own = None;
        }
    }

    /// Pede o conteúdo da área de transferência. Chega por `pasted` (e `wake` acorda a
    /// janela quando a thread terminar de ler).
    pub(crate) fn paste(&self, request: PasteRequest, wake: impl Fn() + Send + 'static) {
        let wanted: &[&str] = match request {
            PasteRequest::Text => &TEXT_TYPES,
            PasteRequest::Files => &FILE_TYPES,
        };
        // Copiado aqui mesmo: sem passar pelo clover.
        if self.own.is_some() {
            for mime in wanted {
                if let Some(bytes) = self.own_bytes(mime) {
                    if let Some(pasted) = decode(request, mime, &bytes) {
                        let _ = self.pasted_sender.send(pasted);
                        wake();
                    }
                    return;
                }
            }
            return;
        }
        let Some(offer) = self.device.as_ref().and_then(|d| d.data().selection_offer()) else {
            return;
        };
        let chosen = offer.with_mime_types(|types| {
            wanted
                .iter()
                .find(|mime| types.iter().any(|t| t == *mime))
                .map(|mime| mime.to_string())
        });
        let Some(mime) = chosen else {
            return;
        };
        let Ok(pipe) = offer.receive(mime.clone()) else {
            return;
        };
        let mut file = std::fs::File::from(OwnedFd::from(pipe));
        let sender = self.pasted_sender.clone();
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            if file.read_to_end(&mut bytes).is_ok()
                && let Some(pasted) = decode(request, &mime, &bytes)
            {
                let _ = sender.send(pasted);
                wake();
            }
        });
    }
}

/// Os bytes recebidos viram texto ou lista de arquivos.
fn decode(request: PasteRequest, mime: &str, bytes: &[u8]) -> Option<Pasted> {
    let text = String::from_utf8_lossy(bytes).into_owned();
    match request {
        PasteRequest::Text => Some(Pasted::Text(text)),
        PasteRequest::Files => FileList::parse(mime, &text).map(Pasted::Files),
    }
}
