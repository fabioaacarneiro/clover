//! Atende as capturas de tela no fim de cada quadro (D28). Só aqui existe a placa de
//! vídeo (o `GlesRenderer` mora no backend), então os pedidos esperam numa lista e
//! os três backends chamam `serve` depois de desenhar os monitores.
//!
//! Pedidos atendidos aqui: os do protocolo `wlr-screencopy` (`handlers/screencopy.rs`)
//! e os prints das teclas (`screenshot.rs`).

use std::collections::{HashMap, HashSet};
use std::time::Duration;

use smithay::{
    backend::renderer::gles::GlesRenderer,
    output::Output,
    reexports::wayland_protocols_wlr::screencopy::v1::server::zwlr_screencopy_frame_v1,
    reexports::wayland_server::{Resource, backend::ClientId},
    utils::{Clock, Monotonic, Physical, Rectangle},
};

use clover_config::ScreenshotArg;

use crate::frozen::FrozenScreen;
use crate::handlers::screencopy::{PendingCopy, write_shm};
use crate::render::{CaptureCanvas, draw_capture, read_capture};
use crate::screencopy_logic::{
    CopyCheck, clip_damage, crop_rgba, physical_region, refuse_reason, should_wait,
};
use crate::screenshot::{OutputImage, compose_outputs, encode_png, save_png_file};
use crate::state::Clover;

/// As telas de captura guardadas, uma por monitor e por "com/sem seta".
#[derive(Default)]
pub struct CaptureState {
    canvases: HashMap<(String, bool), CaptureCanvas>,
    /// Os apps que já receberam a imagem atual de cada tela (esvazia quando a tela
    /// muda). Decide se um `copy_with_damage` espera (`should_wait`).
    seen: HashMap<(String, bool), HashSet<ClientId>>,
}

/// As imagens de todos os monitores e a posição lógica de cada um (na mesma ordem).
type AllOutputs = (Vec<OutputImage>, Vec<Rectangle<i32, smithay::utils::Logical>>);

/// Um monitor desenhado neste quadro: o dano e, se alguém precisou, os pixels.
struct Drawn {
    damage: Vec<Rectangle<i32, Physical>>,
    rgba: Option<Vec<u8>>,
    width: i32,
}

/// Atende o que estiver pedido. Chamado pelos backends depois de cada quadro.
pub fn serve(state: &mut Clover, renderer: &mut GlesRenderer) {
    serve_screencopy(state, renderer);
    if let Some(kind) = state.screenshot_pending.take() {
        serve_screenshot(state, renderer, kind);
    }
}

/// As teclas de print: a tela toda ou a janela ativa, para a área de transferência
/// ou para um arquivo. Sem a seta do mouse.
fn serve_screenshot(state: &mut Clover, renderer: &mut GlesRenderer, kind: ScreenshotArg) {
    // A tela bloqueada nunca é capturada.
    if state.lock.is_some() {
        return;
    }
    let result = match kind {
        ScreenshotArg::Screen => screen_to_clipboard(state, renderer),
        ScreenshotArg::Save => screen_to_file(state, renderer),
        ScreenshotArg::Window => window_to_clipboard(state, renderer),
        ScreenshotArg::Snip => open_snip(state, renderer),
    };
    if let Err(e) = result {
        tracing::warn!("screenshot failed: {e}");
    }
}

/// PrtSc: todos os monitores, numa imagem só, para a área de transferência.
fn screen_to_clipboard(state: &mut Clover, renderer: &mut GlesRenderer) -> Result<(), String> {
    let (images, _) = capture_all(state, renderer)?;
    let all: Vec<&OutputImage> = images.iter().collect();
    let (rgba, width, height) = compose_outputs(&all);
    let png = encode_png(rgba, width, height)?;
    state.copy_png_to_clipboard(png);
    Ok(())
}

/// Win+PrtSc: todos os monitores num arquivo, e a tela escurece um instante.
fn screen_to_file(state: &mut Clover, renderer: &mut GlesRenderer) -> Result<(), String> {
    let (images, geometries) = capture_all(state, renderer)?;
    let all: Vec<&OutputImage> = images.iter().collect();
    let (rgba, width, height) = compose_outputs(&all);
    let path = save_png_file(&encode_png(rgba, width, height)?)?;
    tracing::info!("screenshot saved to {}", path.display());
    state.flash_screen(FrozenScreen::new(images, geometries));
    Ok(())
}

/// Win+Shift+S: congela a tela e abre o recorte (`snip.rs`).
fn open_snip(state: &mut Clover, renderer: &mut GlesRenderer) -> Result<(), String> {
    if state.snip.is_some() {
        return Ok(());
    }
    let (images, geometries) = capture_all(state, renderer)?;
    state.open_snip(FrozenScreen::new(images, geometries));
    Ok(())
}

/// Alt+PrtSc: a janela ativa (com a moldura), recortada da imagem do monitor dela.
fn window_to_clipboard(state: &mut Clover, renderer: &mut GlesRenderer) -> Result<(), String> {
    let window = state.focused_window().ok_or("no active window")?;
    let area = state
        .window_frame_rect(&window)
        .ok_or("window is not on screen")?;
    let output = state
        .space
        .outputs_for_element(&window)
        .into_iter()
        .next()
        .ok_or("window is not on an output")?;
    let geometry = state
        .space
        .output_geometry(&output)
        .ok_or("output without geometry")?;
    let size = output.current_mode().ok_or("output without mode")?.size;
    let scale = output.current_scale().fractional_scale();
    let region = physical_region(
        area.loc.x - geometry.loc.x,
        area.loc.y - geometry.loc.y,
        area.size.w,
        area.size.h,
        (size.w, size.h),
        scale,
    )
    .ok_or("window is outside the output")?;
    let rgba = capture_one(state, renderer, &output)?;
    let piece = crop_rgba(&rgba, size.w, region);
    let png = encode_png(piece, region.size.w, region.size.h)?;
    state.copy_png_to_clipboard(png);
    Ok(())
}

/// Os pixels de um monitor, sem a seta.
fn capture_one(state: &mut Clover, renderer: &mut GlesRenderer, output: &Output) -> Result<Vec<u8>, String> {
    draw_output(state, renderer, output, false)?;
    read_pixels(state, renderer, &(output.name(), false)).ok_or_else(|| "read failed".to_string())
}

/// Todos os monitores, com a posição lógica de cada um.
fn capture_all(state: &mut Clover, renderer: &mut GlesRenderer) -> Result<AllOutputs, String> {
    let outputs: Vec<Output> = state.space.outputs().cloned().collect();
    let mut images = Vec::new();
    let mut geometries = Vec::new();
    for output in outputs {
        let geometry = state
            .space
            .output_geometry(&output)
            .ok_or("output without geometry")?;
        let size = output.current_mode().ok_or("output without mode")?.size;
        let rgba = capture_one(state, renderer, &output)?;
        images.push(OutputImage {
            x: geometry.loc.x,
            y: geometry.loc.y,
            scale: output.current_scale().fractional_scale(),
            width: size.w,
            height: size.h,
            rgba,
        });
        geometries.push(geometry);
    }
    if images.is_empty() {
        return Err("no outputs".into());
    }
    Ok((images, geometries))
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
