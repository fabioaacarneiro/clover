//! Atende as capturas de tela no fim de cada quadro (D28). Só aqui existe a placa de
//! vídeo (o `GlesRenderer` mora no backend), então os pedidos esperam numa lista e
//! os três backends chamam `serve` depois de desenhar os monitores.
//!
//! Pedidos atendidos aqui: os do protocolo `wlr-screencopy` (`handlers/screencopy.rs`).

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use smithay::{
    backend::renderer::gles::GlesRenderer,
    output::Output,
    reexports::wayland_protocols_wlr::screencopy::v1::server::zwlr_screencopy_frame_v1,
    reexports::wayland_server::{Resource, backend::ClientId},
    utils::{Clock, Monotonic, Physical, Rectangle},
};

use crate::handlers::screencopy::{PendingCopy, write_shm};
use crate::render::{CaptureCanvas, draw_capture, read_capture};
use crate::screencopy_logic::{CopyCheck, clip_damage, crop_rgba, refuse_reason, should_wait};
use crate::state::Clover;

/// As telas de captura guardadas, uma por monitor e por "com/sem seta".
#[derive(Default)]
pub struct CaptureState {
    canvases: HashMap<(String, bool), CaptureCanvas>,
    /// Os apps que já receberam a imagem atual de cada tela (esvazia quando a tela
    /// muda). Decide se um `copy_with_damage` espera (`should_wait`).
    seen: HashMap<(String, bool), HashSet<ClientId>>,
}

/// Um monitor desenhado neste quadro: o dano e, se alguém precisou, os pixels.
struct Drawn {
    damage: Vec<Rectangle<i32, Physical>>,
    rgba: Option<Vec<u8>>,
    width: i32,
}

/// Atende o que estiver pedido. Chamado pelos backends depois de cada quadro.
pub fn serve(state: &mut Clover, renderer: &mut GlesRenderer) {
    serve_screencopy(state, renderer);
}

/// Os pedidos do `wlr-screencopy`: copia, recusa ou deixa esperando (`copy_with_damage`
/// numa tela que não mudou).
fn serve_screencopy(state: &mut Clover, renderer: &mut GlesRenderer) {
    if state.screencopy_pending.is_empty() {
        return;
    }
    forget_old_canvases(state);
    let pending = std::mem::take(&mut state.screencopy_pending);
    let mut drawn: HashMap<(String, bool), Drawn> = HashMap::new();
    let mut waiting = Vec::new();
    for copy in pending {
        if !copy.frame.is_alive() {
            continue;
        }
        let info = copy.info();
        let output_present = match &info.output {
            Some(o) => state.space.outputs().any(|x| x == o),
            None => false,
        };
        let check = CopyCheck {
            buffer_ok: true, // conferido no `copy`
            output_present,
            capture_enabled: state.config.general.screen_capture,
            locked: state.lock.is_some(),
        };
        if let Some(reason) = refuse_reason(check) {
            tracing::debug!("screencopy refused: {reason}");
            copy.frame.failed();
            continue;
        }
        let (Some(output), Some(region)) = (info.output.clone(), info.region) else {
            copy.frame.failed();
            continue;
        };
        let key = (output.name(), info.with_cursor);
        if !drawn.contains_key(&key) {
            match draw_output(state, renderer, &output, info.with_cursor) {
                Ok(d) => {
                    drawn.insert(key.clone(), d);
                }
                Err(e) => {
                    tracing::warn!("screencopy: {e}");
                    copy.frame.failed();
                    continue;
                }
            }
        }
        let frame = drawn.get_mut(&key).expect("drawn above");
        let client = copy.frame.client().map(|c| c.id());
        let seen = state.capture.seen.entry(key.clone()).or_default();
        let client_saw_current = client.as_ref().is_some_and(|c| seen.contains(c));
        // `copy_with_damage` numa tela parada que o app já viu: espera a tela mudar.
        if should_wait(copy.with_damage, frame.damage.is_empty(), client_saw_current) {
            waiting.push(copy);
            continue;
        }
        if let Some(client) = client {
            seen.insert(client);
        }
        if frame.rgba.is_none() {
            frame.rgba = read_pixels(state, renderer, &key);
        }
        match &frame.rgba {
            Some(rgba) => answer(&copy, rgba, frame.width, region, &frame.damage),
            None => copy.frame.failed(),
        }
    }
    // Pedidos que chegaram enquanto este quadro era atendido ficam também.
    waiting.append(&mut state.screencopy_pending);
    state.screencopy_pending = waiting;
}

/// Desenha um monitor na tela de captura dele (criada na primeira vez).
fn draw_output(
    state: &mut Clover,
    renderer: &mut GlesRenderer,
    output: &Output,
    with_cursor: bool,
) -> Result<Drawn, String> {
    let key = (output.name(), with_cursor);
    // A tela sai do mapa enquanto desenha (o desenho também precisa do `state`).
    let mut canvas = match state.capture.canvases.remove(&key) {
        Some(c) if c.fits(output) => c,
        _ => CaptureCanvas::new(renderer, output)?,
    };
    let result = draw_capture(state, renderer, output, &mut canvas, with_cursor);
    let width = canvas.size().w;
    state.capture.canvases.insert(key.clone(), canvas);
    let damage = result?;
    // A imagem mudou: ninguém viu a nova ainda.
    if !damage.is_empty() {
        state.capture.seen.remove(&key);
    }
    Ok(Drawn {
        damage,
        rgba: None,
        width,
    })
}

/// Lê os pixels da tela de captura já desenhada.
fn read_pixels(state: &mut Clover, renderer: &mut GlesRenderer, key: &(String, bool)) -> Option<Vec<u8>> {
    let canvas = state.capture.canvases.get_mut(key)?;
    match read_capture(renderer, canvas) {
        Ok(rgba) => Some(rgba),
        Err(e) => {
            tracing::warn!("screencopy: read failed: {e}");
            None
        }
    }
}

/// Copia o pedaço pedido no buffer do app e avisa: `flags`, `damage` (no
/// `copy_with_damage`) e `ready` com o horário.
fn answer(
    copy: &PendingCopy,
    rgba: &[u8],
    width: i32,
    region: Rectangle<i32, Physical>,
    damage: &[Rectangle<i32, Physical>],
) {
    let piece = crop_rgba(rgba, width, region);
    if !write_shm(&copy.buffer, &piece, region.size.w, region.size.h) {
        copy.frame.failed();
        return;
    }
    copy.frame.flags(zwlr_screencopy_frame_v1::Flags::empty());
    if copy.with_damage {
        let mut inside = clip_damage(damage, region);
        if inside.is_empty() {
            inside.push(Rectangle::from_size(region.size));
        }
        for r in inside {
            copy.frame
                .damage(r.loc.x as u32, r.loc.y as u32, r.size.w as u32, r.size.h as u32);
        }
    }
    let now: Duration = Clock::<Monotonic>::new().now().into();
    let secs = now.as_secs();
    copy.frame
        .ready((secs >> 32) as u32, secs as u32, now.subsec_nanos());
}

/// Joga fora as telas de monitores que saíram.
fn forget_old_canvases(state: &mut Clover) {
    let names: Vec<String> = state.space.outputs().map(|o| o.name()).collect();
    state.capture.canvases.retain(|(name, _), _| names.contains(name));
    state.capture.seen.retain(|(name, _), _| names.contains(name));
}
