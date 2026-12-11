//! Backend sem tela (testes, regra 17 do CONTEXT): o clover desenha na GPU pelo
//! render node (`/dev/dri/renderD128`), numa textura fora da tela. Nenhuma janela
//! aparece para quem está usando o computador.
//!
//! Variáveis: `CLOVER_HEADLESS_SIZE=1280x800`, `CLOVER_HEADLESS_SCALE=1.25`,
//! `CLOVER_HEADLESS_DEVICE=/dev/dri/renderD128`, `CLOVER_HEADLESS_CURSOR=1` (desenha a
//! seta do mouse, como na sessão de verdade), `CLOVER_HEADLESS_OUTPUTS=2` (monitores
//! lado a lado; a captura junta todos numa imagem).

use std::time::Duration;

use smithay::{
    backend::{
        allocator::{Fourcc, gbm::GbmDevice},
        drm::DrmDeviceFd,
        egl::{EGLContext, EGLDisplay},
        renderer::{
            Bind, Offscreen,
            damage::OutputDamageTracker,
            gles::{GlesRenderer, GlesTexture},
        },
    },
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::calloop::{
        EventLoop,
        timer::{TimeoutAction, Timer},
    },
    utils::{DeviceFd, Physical, Size, Transform},
};

use super::{Backend, CalloopData};

pub struct HeadlessBackend {
    pub renderer: GlesRenderer,
    /// Os monitores inventados, lado a lado (`CLOVER_HEADLESS_OUTPUTS`).
    heads: Vec<Head>,
}

/// Um monitor inventado: a textura onde ele é desenhado.
struct Head {
    target: GlesTexture,
    output: Output,
    size: Size<i32, Physical>,
    damage_tracker: OutputDamageTracker,
    /// O alvo já tem um quadro (o próximo pode desenhar só o que mudou).
    drawn: bool,
}

fn parse_size(text: &str) -> Option<(i32, i32)> {
    let (w, h) = text.trim().split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

/// Uma variável de ambiente lida como número (ou o padrão).
fn env_number<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(default)
}

pub fn init(
    event_loop: &mut EventLoop<CalloopData>,
    data: &mut CalloopData,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::var("CLOVER_HEADLESS_DEVICE").unwrap_or_else(|_| "/dev/dri/renderD128".into());
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .map_err(|e| format!("cannot open {path}: {e}"))?;
    let fd = DrmDeviceFd::new(DeviceFd::from(std::os::fd::OwnedFd::from(file)));
    let gbm = GbmDevice::new(fd)?;
    // Seguro: o display EGL guarda uma cópia do dispositivo GBM, que vive junto com ele.
    let egl = unsafe { EGLDisplay::new(gbm)? };
    let context = EGLContext::new(&egl)?;
    // Seguro: o contexto acabou de ser criado e só este renderizador o usa.
    let mut renderer = unsafe { GlesRenderer::new(context)? };

    let (w, h) = std::env::var("CLOVER_HEADLESS_SIZE")
        .ok()
        .as_deref()
        .and_then(parse_size)
        .unwrap_or((1280, 800));
    let scale: f64 = env_number("CLOVER_HEADLESS_SCALE", 1.0);
    let count: i32 = env_number("CLOVER_HEADLESS_OUTPUTS", 1).clamp(1, 4);
    let mut heads = Vec::new();
    for index in 0..count {
        // Lado a lado: o segundo começa onde o primeiro termina (em pontos lógicos).
        let x = (w as f64 / scale).round() as i32 * index;
        heads.push(make_head(&mut renderer, data, index + 1, (w, h), scale, x)?);
    }
    data.state.write_outputs_info();
    data.state.start_dmabuf(&renderer);
    data.backend = Backend::Headless(Box::new(HeadlessBackend { renderer, heads }));
    tracing::info!("headless: {count} output(s) {w}x{h} at scale {scale} ({path})");

    // 60 quadros por segundo enquanto algo muda; os apps sempre recebem o aviso de
    // quadro (sem vblank, o quadro conta como apresentado na hora).
    event_loop
        .handle()
        .insert_source(Timer::from_duration(Duration::from_millis(16)), |_, _, data| {
            render(data);
            TimeoutAction::ToDuration(Duration::from_millis(16))
        })?;
    Ok(())
}

/// Cria o monitor `HEADLESS-<number>` em `x` (pontos lógicos) com a sua textura.
fn make_head(
    renderer: &mut GlesRenderer,
    data: &mut CalloopData,
    number: i32,
    (w, h): (i32, i32),
    scale: f64,
    x: i32,
) -> Result<Head, Box<dyn std::error::Error>> {
    let size: Size<i32, Physical> = (w, h).into();
    let target: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, (w, h).into())?;
    let mode = Mode {
        size,
        refresh: 60_000,
    };
    let output = Output::new(
        format!("HEADLESS-{number}"),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "clover".into(),
            model: "Headless".into(),
        },
    );
    let _global = output.create_global::<crate::state::Clover>(&data.state.display_handle);
    output.change_current_state(
        Some(mode),
        Some(Transform::Normal),
        Some(Scale::Fractional(scale)),
        Some((x, 0).into()),
    );
    output.set_preferred(mode);
    data.state.space.map_output(&output, (x, 0));
    Ok(Head {
        damage_tracker: OutputDamageTracker::from_output(&output),
        target,
        output,
        size,
        drawn: false,
    })
}

pub fn render(data: &mut CalloopData) {
    let CalloopData { state, backend } = data;
    let Backend::Headless(hb) = backend else { return };
    let HeadlessBackend { renderer, heads } = &mut **hb;
    // A captura junta os monitores lado a lado numa imagem só.
    let shot = state.screenshot_request.take();
    let mut frames = Vec::new();
    for head in heads.iter_mut() {
        if !(state.dirty || shot.is_some() || !head.drawn) {
            continue;
        }
        match render_head(state, renderer, head, shot.is_some()) {
            Ok(Some(rgba)) => frames.push(rgba),
            Ok(None) => {}
            Err(e) => tracing::warn!("headless render failed: {e}"),
        }
    }
    state.dirty = false;
    if let Some(path) = shot {
        let (w, h) = heads.first().map(|h| (h.size.w, h.size.h)).unwrap_or((0, 0));
        let joined = join_side_by_side(&frames, w as usize, h as usize);
        match crate::render::save_png(joined, w as u32 * frames.len() as u32, h as u32, &path) {
            Ok(()) => tracing::info!("screenshot saved to {}", path.display()),
            Err(e) => tracing::warn!("screenshot failed: {e}"),
        }
    }
    crate::capture::serve(state, renderer);
    for head in heads.iter() {
        crate::render::send_frames(state, &head.output);
    }
}

/// Desenha um monitor. Com `capture`, desenha o quadro inteiro e devolve os pixels.
fn render_head(
    state: &mut crate::state::Clover,
    renderer: &mut GlesRenderer,
    head: &mut Head,
    capture: bool,
) -> Result<Option<Vec<u8>>, String> {
    let mut fb = renderer.bind(&mut head.target).map_err(|e| format!("{e:?}"))?;
    let age = if head.drawn && !capture { 1 } else { 0 };
    let target = crate::render::Target {
        fb: &mut fb,
        damage_tracker: &mut head.damage_tracker,
        age,
        output: &head.output,
        size: head.size,
        flipped: false,
        // Teste da seta do mouse da sessão de verdade.
        with_cursor: std::env::var_os("CLOVER_HEADLESS_CURSOR").is_some(),
    };
    crate::render::render_output(state, renderer, target);
    head.drawn = true;
    if !capture {
        return Ok(None);
    }
    crate::render::read_frame(renderer, &fb, head.size, false).map(Some)
}

/// Junta imagens RGBA de `w`×`h` lado a lado (da esquerda para a direita).
fn join_side_by_side(frames: &[Vec<u8>], w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(frames.len() * w * h * 4);
    for row in 0..h {
        for frame in frames {
            out.extend_from_slice(&frame[row * w * 4..(row + 1) * w * 4]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn junta_lado_a_lado() {
        // Duas imagens 1×2: a da esquerda (1, 2), a da direita (3, 4).
        let left = [[1u8; 4], [2u8; 4]].concat();
        let right = [[3u8; 4], [4u8; 4]].concat();
        let joined = join_side_by_side(&[left, right], 1, 2);
        assert_eq!(joined, [[1u8; 4], [3u8; 4], [2u8; 4], [4u8; 4]].concat());
    }
}
