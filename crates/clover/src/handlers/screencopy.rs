//! O protocolo `zwlr_screencopy_manager_v1` (versão 3): apps como o `grim`, o OBS e o
//! `xdg-desktop-portal-wlr` (compartilhar a tela no navegador) pedem a imagem de um
//! monitor ou de um pedaço dele.
//!
//! Como funciona:
//! 1. o app pede a captura (`capture_output` ou `capture_output_region`); o clover
//!    responde com o buffer que aceita (`buffer` + `buffer_done`);
//! 2. o app cria um buffer `wl_shm` desse tamanho e manda `copy` (ou
//!    `copy_with_damage`, que espera a tela mudar);
//! 3. o pedido fica em `Clover::screencopy_pending` até o próximo quadro; quem o
//!    atende é o `capture.rs` (precisa da placa de vídeo, que mora no backend).
//!
//! Escrito à mão porque o Smithay 0.7 não tem um módulo de captura (D28). As contas
//! (pedaço da tela, conferir o buffer, quando recusar) estão em `screencopy_logic.rs`.

use std::sync::atomic::{AtomicBool, Ordering};

use smithay::{
    output::Output,
    reexports::{
        wayland_protocols_wlr::screencopy::v1::server::{
            zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
            zwlr_screencopy_manager_v1::{self, ZwlrScreencopyManagerV1},
        },
        wayland_server::{
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
            protocol::{wl_buffer::WlBuffer, wl_shm},
        },
    },
    utils::{Physical, Rectangle},
    wayland::shm,
};

use crate::screencopy_logic::{BufferSpec, buffer_ok, physical_region, whole_output};
use crate::state::Clover;

/// Versão do protocolo oferecida (a 3 tem `buffer_done`, que o `grim` espera).
pub const VERSION: u32 = 3;

/// O que o clover lembra de cada captura pedida (fica no próprio objeto do protocolo).
pub struct FrameInfo {
    /// O monitor (`None`: o app mandou um monitor que o clover não conhece).
    pub output: Option<Output>,
    /// O pedaço a copiar, em pixels físicos do monitor (`None`: nada a copiar).
    pub region: Option<Rectangle<i32, Physical>>,
    /// Desenhar a seta do mouse na cópia.
    pub with_cursor: bool,
    /// Já recebeu um `copy` (o protocolo só deixa um).
    used: AtomicBool,
}

/// Um pedido de cópia esperando o próximo quadro.
pub struct PendingCopy {
    pub frame: ZwlrScreencopyFrameV1,
    pub buffer: WlBuffer,
    /// `copy_with_damage`: só copia quando a tela mudar.
    pub with_damage: bool,
}

impl PendingCopy {
    pub fn info(&self) -> &FrameInfo {
        self.frame
            .data::<FrameInfo>()
            .expect("screencopy frame without FrameInfo")
    }
}

impl GlobalDispatch<ZwlrScreencopyManagerV1, ()> for Clover {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ZwlrScreencopyManagerV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for Clover {
    fn request(
        _state: &mut Self,
        _client: &Client,
        _resource: &ZwlrScreencopyManagerV1,
        request: zwlr_screencopy_manager_v1::Request,
        _data: &(),
        _handle: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        // O retângulo pedido (`None`: o monitor inteiro).
        let (frame, overlay_cursor, wl_output, rect) = match request {
            zwlr_screencopy_manager_v1::Request::CaptureOutput {
                frame,
                overlay_cursor,
                output,
            } => (frame, overlay_cursor, output, None),
            zwlr_screencopy_manager_v1::Request::CaptureOutputRegion {
                frame,
                overlay_cursor,
                output,
                x,
                y,
                width,
                height,
            } => (frame, overlay_cursor, output, Some((x, y, width, height))),
            _ => return,
        };
        let output = Output::from_resource(&wl_output);
        let region = output.as_ref().and_then(|o| region_of(o, rect));
        let info = FrameInfo {
            output,
            region,
            with_cursor: overlay_cursor != 0,
            used: AtomicBool::new(false),
        };
        let frame = data_init.init(frame, info);
        announce_buffer(&frame);
    }
}

/// O pedaço do monitor em pixels físicos (o monitor inteiro quando `rect` é `None`).
fn region_of(output: &Output, rect: Option<(i32, i32, i32, i32)>) -> Option<Rectangle<i32, Physical>> {
    let size = output.current_mode()?.size;
    let size = (size.w, size.h);
    match rect {
        None => Some(whole_output(size)),
        Some((x, y, w, h)) => {
            let scale = output.current_scale().fractional_scale();
            physical_region(x, y, w, h, size, scale)
        }
    }
}

/// Diz ao app o buffer que o clover aceita; sem nada a copiar, recusa logo.
fn announce_buffer(frame: &ZwlrScreencopyFrameV1) {
    let Some(region) = frame.data::<FrameInfo>().and_then(|i| i.region) else {
        frame.failed();
        return;
    };
    let spec = BufferSpec::for_region(region);
    frame.buffer(
        wl_shm::Format::Xbgr8888,
        spec.width as u32,
        spec.height as u32,
        spec.stride as u32,
    );
    if frame.version() >= 3 {
        frame.buffer_done();
    }
}

impl Dispatch<ZwlrScreencopyFrameV1, FrameInfo> for Clover {
    fn request(
        state: &mut Self,
        _client: &Client,
        frame: &ZwlrScreencopyFrameV1,
        request: zwlr_screencopy_frame_v1::Request,
        info: &FrameInfo,
        _handle: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        let (buffer, with_damage) = match request {
            zwlr_screencopy_frame_v1::Request::Copy { buffer } => (buffer, false),
            zwlr_screencopy_frame_v1::Request::CopyWithDamage { buffer } => (buffer, true),
            zwlr_screencopy_frame_v1::Request::Destroy => {
                state.screencopy_pending.retain(|p| p.frame != *frame);
                return;
            }
            _ => return,
        };
        if info.used.swap(true, Ordering::Relaxed) {
            frame.post_error(
                zwlr_screencopy_frame_v1::Error::AlreadyUsed,
                "frame already copied",
            );
            return;
        }
        let Some(region) = info.region else {
            frame.failed();
            return;
        };
        if !shm_buffer_matches(&buffer, BufferSpec::for_region(region)) {
            tracing::debug!("screencopy: buffer does not match");
            frame.failed();
            return;
        }
        state.screencopy_pending.push(PendingCopy {
            frame: frame.clone(),
            buffer,
            with_damage,
        });
        // Um quadro novo atende o pedido (o `copy_with_damage` só se a tela mudou).
        state.dirty = true;
    }
}

/// O buffer é `wl_shm` no formato e no tamanho anunciados (dmabuf não é oferecido).
fn shm_buffer_matches(buffer: &WlBuffer, expected: BufferSpec) -> bool {
    let got = shm::with_buffer_contents(buffer, |_, _, data| {
        let spec = BufferSpec {
            width: data.width,
            height: data.height,
            stride: data.stride,
        };
        (spec, data.format == wl_shm::Format::Xbgr8888)
    });
    match got {
        Ok((spec, format_ok)) => buffer_ok(expected, spec, format_ok),
        Err(_) => false,
    }
}

/// Escreve os pixels RGBA (de cima para baixo, `width` pixels por linha) no buffer
/// `wl_shm` do app. `Xbgr8888` guarda os bytes na mesma ordem (R, G, B, X).
pub fn write_shm(buffer: &WlBuffer, rgba: &[u8], width: i32, height: i32) -> bool {
    let result = shm::with_buffer_contents_mut(buffer, |ptr, len, data| {
        let row_bytes = width as usize * 4;
        let stride = data.stride as usize;
        let offset = data.offset as usize;
        let needed = offset + stride * (height as usize - 1) + row_bytes;
        if needed > len {
            return false;
        }
        // Seguro: o Smithay entrega o ponteiro e o tamanho (`len`) da memória
        // compartilhada do app, mapeada enquanto a função roda; o laço só escreve
        // até `needed`, que acabou de ser conferido contra `len`.
        let memory = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
        for row in 0..height as usize {
            let to = offset + row * stride;
            let from = row * row_bytes;
            memory[to..to + row_bytes].copy_from_slice(&rgba[from..from + row_bytes]);
        }
        true
    });
    result.unwrap_or(false)
}
