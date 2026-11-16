//! Backend sem tela (testes, regra 17 do CONTEXT): o olwm desenha na GPU pelo
//! render node (`/dev/dri/renderD128`), numa textura fora da tela. Nenhuma janela
//! aparece para quem está usando o computador.
//!
//! Variáveis: `OLWM_HEADLESS_SIZE=1280x800`, `OLWM_HEADLESS_SCALE=1.25`,
//! `OLWM_HEADLESS_DEVICE=/dev/dri/renderD128`, `OLWM_HEADLESS_CURSOR=1` (desenha a
//! seta do mouse, como na sessão de verdade).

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
    pub target: GlesTexture,
    pub output: Output,
    pub size: Size<i32, Physical>,
    pub damage_tracker: OutputDamageTracker,
    /// O alvo já tem um quadro (o próximo pode desenhar só o que mudou).
    drawn: bool,
}

fn parse_size(text: &str) -> Option<(i32, i32)> {
    let (w, h) = text.trim().split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?))
}

pub fn init(
    event_loop: &mut EventLoop<CalloopData>,
    data: &mut CalloopData,
) -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::var("OLWM_HEADLESS_DEVICE").unwrap_or_else(|_| "/dev/dri/renderD128".into());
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

    let (w, h) = std::env::var("OLWM_HEADLESS_SIZE")
        .ok()
        .as_deref()
        .and_then(parse_size)
        .unwrap_or((1280, 800));
    let scale: f64 = std::env::var("OLWM_HEADLESS_SCALE")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(1.0);
    let size: Size<i32, Physical> = (w, h).into();
    let target: GlesTexture = renderer.create_buffer(Fourcc::Abgr8888, (w, h).into())?;

    let mode = Mode {
        size,
        refresh: 60_000,
    };
    let output = Output::new(
        "HEADLESS-1".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "olwm".into(),
            model: "Headless".into(),
        },
    );
    let _global = output.create_global::<crate::state::Olwm>(&data.state.display_handle);
    output.change_current_state(
        Some(mode),
        Some(Transform::Normal),
        Some(Scale::Fractional(scale)),
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    data.state.space.map_output(&output, (0, 0));
    data.state.write_outputs_info();
    let damage_tracker = OutputDamageTracker::from_output(&output);
    data.backend = Backend::Headless(Box::new(HeadlessBackend {
        renderer,
        target,
        output,
        size,
        damage_tracker,
        drawn: false,
    }));
    tracing::info!("headless output {w}x{h} at scale {scale} ({path})");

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

pub fn render(data: &mut CalloopData) {
    let CalloopData { state, backend } = data;
    let Backend::Headless(hb) = backend else { return };
    let HeadlessBackend {
        renderer,
        target,
        output,
        size,
        damage_tracker,
        drawn,
    } = &mut **hb;
    if state.dirty || state.screenshot_request.is_some() || !*drawn {
        state.dirty = false;
        let ok = match renderer.bind(target) {
            Ok(mut fb) => {
                let age = if *drawn { 1 } else { 0 };
                let target = crate::render::Target {
                    fb: &mut fb,
                    damage_tracker,
                    age,
                    output,
                    size: *size,
                    flipped: false,
                    // Teste da seta do mouse da sessão de verdade.
                    with_cursor: std::env::var_os("OLWM_HEADLESS_CURSOR").is_some(),
                };
                crate::render::render_output(state, renderer, target);
                true
            }
            Err(e) => {
                tracing::warn!("headless bind failed: {e:?}");
                false
            }
        };
        *drawn = ok;
    }
    crate::render::send_frames(state, output);
}
