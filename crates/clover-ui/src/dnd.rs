//! Arrastar e soltar arquivos entre apps (o `wl_data_device` do Wayland):
//!
//! - **Levar para fora**: o app chama `ui.start_drag_files(caminhos)` (o gerenciador
//!   de arquivos faz isso quando o mouse sai da janela arrastando itens). A janela
//!   começa um arrasto do Wayland oferecendo a lista de arquivos (`text/uri-list`);
//!   quem recebe copia ou move os arquivos.
//! - **Receber**: enquanto outro app arrasta arquivos por cima da janela,
//!   `Input::drag_over` fica ligado e `Input::pointer` segue a posição (os widgets
//!   acendem como com o mouse). Ao soltar, a lista chega em `Input::dropped_files`
//!   num quadro seguinte (lida numa thread), com o lugar onde caiu.

use std::io::{Read, Write};
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::mpsc;

use smithay_client_toolkit::data_device_manager::WritePipe;
use smithay_client_toolkit::data_device_manager::data_offer::DragOffer;
use smithay_client_toolkit::data_device_manager::data_source::DragSource;
use wayland_client::QueueHandle;
use wayland_client::protocol::wl_data_device_manager::DndAction;
use wayland_client::protocol::wl_data_source::WlDataSource;
use wayland_client::protocol::wl_surface::WlSurface;

use crate::clipboard::Clipboard;
use crate::file_list::{FileList, URI_LIST};
use crate::window::Runner;

/// Arquivos soltos na janela e onde caíram (pontos da janela).
pub type Dropped = (FileList, (f32, f32));

pub(crate) struct Dnd {
    /// O arrasto que começamos (vivo até terminar ou ser cancelado) e o que ele leva.
    source: Option<DragSource>,
    source_bytes: Vec<u8>,
    /// O que outro app soltou aqui, esperando a leitura terminar para avisar que
    /// acabou (`finish`).
    dropped_offer: Option<DragOffer>,
    dropped_sender: mpsc::Sender<Dropped>,
    pub(crate) dropped: mpsc::Receiver<Dropped>,
}

impl Dnd {
    pub(crate) fn new() -> Dnd {
        let (dropped_sender, dropped) = mpsc::channel();
        Dnd {
            source: None,
            source_bytes: Vec::new(),
            dropped_offer: None,
            dropped_sender,
            dropped,
        }
    }
}

impl Clipboard {
    /// Começa a arrastar `paths` para fora da janela. `serial`: o do botão apertado
    /// (o Wayland só deixa arrastar com o botão segurado).
    pub(crate) fn start_drag(
        &mut self,
        qh: &QueueHandle<Runner>,
        paths: Vec<PathBuf>,
        surface: &WlSurface,
        serial: u32,
    ) {
        let (Some(manager), Some(device)) = (&self.manager, &self.device) else {
            return;
        };
        let list = FileList { paths, cut: false };
        let actions = DndAction::Copy | DndAction::Move;
        let source = manager.create_drag_and_drop_source(qh, [URI_LIST], actions);
        source.start_drag(device, surface, None, serial);
        self.dnd.source_bytes = list.uri_list().into_bytes();
        self.dnd.source = Some(source);
    }

    /// O pedido veio do nosso arrasto (e não da área de transferência).
    pub(crate) fn is_drag_source(&self, source: &WlDataSource) -> bool {
        self.dnd.source.as_ref().is_some_and(|s| s.inner() == source)
    }

    /// Quem recebeu o arrasto pediu a lista: escreve numa thread.
    pub(crate) fn send_drag(&self, pipe: WritePipe) {
        let bytes = self.dnd.source_bytes.clone();
        let mut file = std::fs::File::from(OwnedFd::from(pipe));
        std::thread::spawn(move || {
            let _ = file.write_all(&bytes);
        });
    }

    /// O arrasto terminou (soltou ou desistiu).
    pub(crate) fn drag_ended(&mut self) {
        self.dnd.source = None;
        self.dnd.source_bytes.clear();
    }

    /// Outro app entrou arrastando: aceita se forem arquivos. Devolve se aceitou.
    pub(crate) fn drag_entered(&mut self) -> bool {
        let Some(offer) = self.drag_offer() else {
            return false;
        };
        let has_files = offer.with_mime_types(|types| types.iter().any(|t| t == URI_LIST));
        if has_files {
            offer.accept_mime_type(offer.serial, Some(URI_LIST.to_string()));
            // Copiar é o normal entre apps; mover também vale se o outro lado quiser.
            offer.set_actions(DndAction::Copy | DndAction::Move, DndAction::Copy);
        } else {
            offer.accept_mime_type(offer.serial, None);
        }
        has_files
    }

    /// Soltou aqui: lê a lista numa thread; `wake` acorda a janela no fim.
    pub(crate) fn dropped_here(&mut self, at: (f32, f32), wake: impl Fn() + Send + 'static) {
        let Some(offer) = self.drag_offer() else {
            return;
        };
        let Ok(pipe) = offer.receive(URI_LIST.to_string()) else {
            offer.destroy();
            return;
        };
        let sender = self.dnd.dropped_sender.clone();
        let mut file = std::fs::File::from(OwnedFd::from(pipe));
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            let _ = file.read_to_end(&mut bytes);
            let text = String::from_utf8_lossy(&bytes);
            if let Some(list) = FileList::parse(URI_LIST, &text) {
                let _ = sender.send((list, at));
            }
            wake();
        });
        self.dnd.dropped_offer = Some(offer);
    }

    /// A lista solta já foi lida: avisa o outro app que acabou.
    pub(crate) fn finish_drop(&mut self) {
        if let Some(offer) = self.dnd.dropped_offer.take() {
            offer.finish();
            offer.destroy();
        }
    }

    fn drag_offer(&self) -> Option<DragOffer> {
        self.device.as_ref()?.data().drag_offer()
    }
}
