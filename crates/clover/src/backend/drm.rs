//! Sessão de verdade: o clover desenha direto na placa de vídeo (DRM/KMS) e lê teclado,
//! mouse e touchpad pelo libinput. É o que roda ao iniciar o `clover` num console de
//! texto (TTY) ou pela tela de login.
//!
//! Peças:
//! - **libseat**: pede ao sistema acesso à placa e aos aparelhos de entrada sem ser
//!   root, e avisa quando você troca de console (`Ctrl+Alt+F2`) e volta;
//! - **DRM**: a placa; cada monitor ligado vira um [`Head`] com o seu `DrmCompositor`
//!   (que monta o quadro e o entrega no *vblank*, a hora em que a tela troca de imagem);
//! - **GBM/EGL/GLES**: buffers na memória da placa e o desenho com OpenGL ES;
//! - **libinput**: teclado, mouse e touchpad;
//! - **udev**: avisa quando um monitor é ligado ou desligado do cabo.

use std::time::{Duration, Instant};

use clover_config::Config;
use smithay::{
    backend::{
        allocator::{
            Fourcc,
            gbm::{GbmAllocator, GbmBufferFlags, GbmDevice},
        },
        drm::{
            DrmDevice, DrmDeviceFd, DrmEvent,
            compositor::{DrmCompositor, FrameFlags},
            exporter::gbm::GbmFramebufferExporter,
        },
        egl::{EGLContext, EGLDisplay},
        input::InputEvent,
        libinput::{LibinputInputBackend, LibinputSessionInterface},
        renderer::gles::GlesRenderer,
        session::{
            Event as SessionEvent, Session,
            libseat::{LibSeatSession, LibSeatSessionNotifier},
        },
        udev::{self, UdevBackend, UdevEvent},
    },
    output::{Mode as OutputMode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::{
            Dispatcher, EventLoop,
            timer::{TimeoutAction, Timer},
        },
        drm::control::{Device as _, Mode as DrmMode, ModeFlags, ModeTypeFlags, connector, crtc},
        input::{self as libinput, Libinput},
        rustix::fs::OFlags,
        wayland_server::backend::GlobalId,
    },
    utils::{DeviceFd, Transform},
};

use super::{Backend, CalloopData};
use crate::outputs::{ModeInfo, choose_mode, place_outputs};
use crate::state::Clover;

type GbmDrmCompositor =
    DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

/// Um monitor ligado.
pub struct Head {
    compositor: GbmDrmCompositor,
    connector: connector::Handle,
    crtc: crtc::Handle,
    name: String,
    output: Output,
    global: GlobalId,
    /// Um quadro foi entregue e espera o vblank desta tela.
    waiting_vblank: bool,
    /// Quando o último quadro foi entregue (para perceber um vblank perdido).
    queued_at: Instant,
    /// O monitor foi desligado por inatividade (ver `idle.rs`).
    powered_off: bool,
}

pub struct DrmBackend {
    pub session: LibSeatSession,
    drm: DrmDevice,
    gbm: GbmDevice<DrmDeviceFd>,
    renderer: GlesRenderer,
    heads: Vec<Head>,
    /// A sessão está ativa (não trocou para outro console).
    active: bool,
    /// Teclados, mouses e touchpads (para reaplicar a configuração).
    devices: Vec<libinput::Device>,
    cursor_size: (u32, u32),
}

/// Um conector com monitor ligado no cabo.
struct Connected {
    handle: connector::Handle,
    name: String,
    size_mm: (u32, u32),
    modes: Vec<DrmMode>,
    /// Controladores (CRTC) que esse conector consegue usar.
    crtcs: Vec<crtc::Handle>,
}

/// Nome do conector como os outros programas mostram (`HDMI-A-1`, `eDP-1`...).
fn connector_name(info: &connector::Info) -> String {
    format!("{}-{}", info.interface().as_str(), info.interface_id())
}

/// Monitores ligados no cabo agora.
fn connected_monitors(drm: &DrmDevice) -> Vec<Connected> {
    let Ok(resources) = drm.resource_handles() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for &handle in resources.connectors() {
        let Ok(info) = drm.get_connector(handle, true) else {
            continue;
        };
        if info.state() != connector::State::Connected || info.modes().is_empty() {
            continue;
        }
        let mut crtcs = Vec::new();
        for encoder in info.encoders() {
            let Ok(encoder) = drm.get_encoder(*encoder) else {
                continue;
            };
            for crtc in resources.filter_crtcs(encoder.possible_crtcs()) {
                if !crtcs.contains(&crtc) {
                    crtcs.push(crtc);
                }
            }
        }
        // Modos entrelaçados (antigos) ficam de fora.
        let modes: Vec<DrmMode> = info
            .modes()
            .iter()
            .filter(|m| !m.flags().contains(ModeFlags::INTERLACE))
            .copied()
            .collect();
        let size_mm = info.size().unwrap_or((0, 0));
        out.push(Connected {
            handle,
            name: connector_name(&info),
            size_mm,
            modes,
            crtcs,
        });
    }
    // Sempre na mesma ordem (o da esquerda é o primeiro pelo nome).
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

/// A resolução do config (ou a preferida do monitor).
fn pick_mode(c: &Connected, config: &Config) -> Option<DrmMode> {
    let wanted = config.outputs.get(&c.name).map(|o| o.mode.as_str()).unwrap_or("");
    let infos: Vec<ModeInfo> = c
        .modes
        .iter()
        .map(|m| ModeInfo {
            width: m.size().0 as i32,
            height: m.size().1 as i32,
            refresh_mhz: m.vrefresh() as i32 * 1000,
            preferred: m.mode_type().contains(ModeTypeFlags::PREFERRED),
        })
        .collect();
    choose_mode(&infos, wanted).map(|i| c.modes[i])
}

impl DrmBackend {
    /// Liga os monitores novos e desliga os que saíram do cabo (ou foram desligados no
    /// config), e arruma a posição de cada um.
    fn configure_outputs(&mut self, state: &mut Clover) {
        let connected = connected_monitors(&self.drm);
        let enabled = |name: &str| state.config.outputs.get(name).is_none_or(|o| o.enabled);

        // Desliga os que não estão mais no cabo ou foram desligados no config.
        let mut i = 0;
        while i < self.heads.len() {
            let head = &self.heads[i];
            let still_there = connected.iter().any(|c| c.handle == head.connector);
            if still_there && enabled(&head.name) {
                i += 1;
                continue;
            }
            let mut old = self.heads.remove(i);
            let _ = old.compositor.clear();
            state.space.unmap_output(&old.output);
            state.display_handle.remove_global::<Clover>(old.global);
            tracing::info!("output {} removed", old.name);
        }

        // Liga os novos.
        for c in &connected {
            let has_head = self.heads.iter().any(|h| h.connector == c.handle);
            if has_head || !enabled(&c.name) {
                continue;
            }
            if let Some(head) = self.start_head(c, &state.config, state) {
                self.heads.push(head);
            }
        }
        self.heads.sort_by(|a, b| a.name.cmp(&b.name));
        self.place_heads(state);
        state.write_outputs_info();
        state.dirty = true;
    }

    /// Posiciona os monitores (os do config onde pedido; os outros lado a lado).
    fn place_heads(&mut self, state: &mut Clover) {
        let sizes: Vec<(i32, i32)> = self
            .heads
            .iter()
            .map(|h| {
                let mode = h.output.current_mode().map(|m| m.size).unwrap_or_default();
                let scale = h.output.current_scale().fractional_scale();
                (
                    (mode.w as f64 / scale).round() as i32,
                    (mode.h as f64 / scale).round() as i32,
                )
            })
            .collect();
        let fixed: Vec<Option<[i32; 2]>> = self
            .heads
            .iter()
            .map(|h| state.config.outputs.get(&h.name).and_then(|o| o.position))
            .collect();
        for (head, pos) in self.heads.iter().zip(place_outputs(&sizes, &fixed)) {
            head.output
                .change_current_state(None, None, None, Some(pos.into()));
            state.space.map_output(&head.output, pos);
        }
    }

    /// Liga um monitor: escolhe controlador e resolução e cria o `DrmCompositor`.
    fn start_head(&mut self, c: &Connected, config: &Config, state: &Clover) -> Option<Head> {
        let used: Vec<crtc::Handle> = self.heads.iter().map(|h| h.crtc).collect();
        let Some(crtc) = c.crtcs.iter().copied().find(|k| !used.contains(k)) else {
            tracing::warn!("{}: no free display controller", c.name);
            return None;
        };
        let mode = pick_mode(c, config)?;
        let surface = match self.drm.create_surface(crtc, mode, &[c.handle]) {
            Ok(s) => s,
            Err(e) => {
                tracing::warn!("{}: {e}", c.name);
                return None;
            }
        };
        let scale = config
            .outputs
            .get(&c.name)
            .map(|o| o.scale)
            .filter(|s| *s > 0.0)
            .unwrap_or(1.0);
        let output = Output::new(
            c.name.clone(),
            PhysicalProperties {
                size: (c.size_mm.0 as i32, c.size_mm.1 as i32).into(),
                subpixel: Subpixel::Unknown,
                make: "clover".into(),
                model: c.name.clone(),
            },
        );
        let global = output.create_global::<Clover>(&state.display_handle);
        let output_mode = OutputMode::from(mode);
        output.change_current_state(
            Some(output_mode),
            Some(Transform::Normal),
            Some(Scale::Fractional(scale)),
            None,
        );
        output.set_preferred(output_mode);

        let allocator = GbmAllocator::new(
            self.gbm.clone(),
            GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
        );
        let exporter = GbmFramebufferExporter::new(self.gbm.clone(), None);
        let formats = self.renderer.egl_context().dmabuf_render_formats().clone();
        let compositor = DrmCompositor::new(
            &output,
            surface,
            None,
            allocator,
            exporter,
            [Fourcc::Xrgb8888, Fourcc::Argb8888],
            formats,
            self.cursor_size.into(),
            Some(self.gbm.clone()),
        );
        let compositor = match compositor {
            Ok(c) => c,
            Err(e) => {
                tracing::warn!("{}: cannot start the output: {e}", c.name);
                state.display_handle.remove_global::<Clover>(global);
                return None;
            }
        };
        let (w, h) = mode.size();
        tracing::info!("output {} at {w}x{h}@{} (scale {scale})", c.name, mode.vrefresh());
        Some(Head {
            compositor,
            connector: c.handle,
            crtc,
            name: c.name.clone(),
            output,
            global,
            waiting_vblank: false,
            queued_at: Instant::now(),
            powered_off: false,
        })
    }

    /// Reaplica velocidade do mouse, toque para clicar etc. (o `config.lua` mudou).
    pub fn apply_input_config(&mut self, config: &Config) {
        for device in &mut self.devices {
            configure_device(device, config);
        }
    }
}

/// Ajusta um aparelho de entrada pelo `config.lua` (`input.mouse` e `input.touchpad`).
fn configure_device(d: &mut libinput::Device, config: &Config) {
    let is_touchpad = d.config_tap_finger_count() > 0;
    if is_touchpad {
        let t = &config.input.touchpad;
        let _ = d.config_tap_set_enabled(t.tap_to_click);
        if d.config_accel_is_available() {
            let _ = d.config_accel_set_speed(t.speed.clamp(-1.0, 1.0));
        }
        if d.config_scroll_has_natural_scroll() {
            let _ = d.config_scroll_set_natural_scroll_enabled(t.natural_scroll);
        }
        if d.config_dwt_is_available() {
            let _ = d.config_dwt_set_enabled(t.disable_while_typing);
        }
    } else {
        let m = &config.input.mouse;
        if d.config_accel_is_available() {
            let _ = d.config_accel_set_speed(m.speed.clamp(-1.0, 1.0));
        }
        if d.config_scroll_has_natural_scroll() {
            let _ = d.config_scroll_set_natural_scroll_enabled(m.natural_scroll);
        }
    }
    if d.config_left_handed_is_available() {
        let _ = d.config_left_handed_set(config.input.mouse.left_handed);
    }
}

/// Espera a sessão ficar ativa (algumas telas de login entregam antes de ativar).
fn wait_active(
    session: &LibSeatSession,
    notifier: LibSeatSessionNotifier,
) -> Result<LibSeatSessionNotifier, Box<dyn std::error::Error>> {
    if session.is_active() {
        return Ok(notifier);
    }
    tracing::info!("waiting for the session to become active");
    let mut waiting: EventLoop<()> = EventLoop::try_new()?;
    let dispatcher = Dispatcher::new(notifier, |_, _, _: &mut ()| {});
    let token = waiting.handle().register_dispatcher(dispatcher.clone())?;
    let deadline = Instant::now() + Duration::from_secs(10);
    while !session.is_active() && Instant::now() < deadline {
        waiting.dispatch(Some(Duration::from_millis(100)), &mut ())?;
    }
    waiting.handle().remove(token);
    drop(waiting);
    if !session.is_active() {
        return Err(
            "the session did not become active in 10 s (is another program using the screen?)".into(),
        );
    }
    Ok(dispatcher.into_source_inner())
}

/// Liga tudo: sessão, placa, monitores, entrada e os avisos (vblank, cabo, console).
pub fn init(
    event_loop: &mut EventLoop<CalloopData>,
    data: &mut CalloopData,
) -> Result<(), Box<dyn std::error::Error>> {
    let (mut session, notifier) = LibSeatSession::new()
        .map_err(|e| format!("no session (start clover from a text console or a login screen): {e}"))?;
    let seat = session.seat();
    let notifier = wait_active(&session, notifier)?;

    // A placa de vídeo principal.
    let gpu = udev::primary_gpu(&seat)?
        .or_else(|| udev::all_gpus(&seat).ok()?.into_iter().next())
        .ok_or("no graphics card found")?;
    tracing::info!("graphics card: {}", gpu.display());
    let flags = OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK;
    let fd = session
        .open(&gpu, flags)
        .map_err(|e| format!("cannot open {}: {e}", gpu.display()))?;
    let fd = DrmDeviceFd::new(DeviceFd::from(fd));
    let (drm, drm_notifier) = DrmDevice::new(fd.clone(), true)?;
    let gbm = GbmDevice::new(fd)?;
    // Seguro: o display EGL guarda uma cópia do GBM, que vive junto com ele.
    let egl = unsafe { EGLDisplay::new(gbm.clone())? };
    let context = EGLContext::new(&egl)?;
    // Seguro: contexto recém-criado, usado só por este renderizador.
    let renderer = unsafe { GlesRenderer::new(context)? };

    let cursor_size = {
        use smithay::reexports::drm::{Device as _, DriverCapability};
        let w = drm
            .get_driver_capability(DriverCapability::CursorWidth)
            .unwrap_or(64) as u32;
        let h = drm
            .get_driver_capability(DriverCapability::CursorHeight)
            .unwrap_or(64) as u32;
        (w.clamp(32, 512), h.clamp(32, 512))
    };

    let mut backend = DrmBackend {
        session: session.clone(),
        drm,
        gbm,
        renderer,
        heads: Vec::new(),
        active: true,
        devices: Vec::new(),
        cursor_size,
    };
    backend.configure_outputs(&mut data.state);
    if backend.heads.is_empty() {
        return Err("no monitor could be started".into());
    }
    // O mouse começa no meio do primeiro monitor.
    let first = data
        .state
        .space
        .outputs()
        .next()
        .and_then(|o| data.state.space.output_geometry(o));
    if let Some(geo) = first {
        data.state.pointer_location = (
            geo.loc.x as f64 + geo.size.w as f64 / 2.0,
            geo.size.h as f64 / 2.0,
        )
            .into();
    }
    data.state.start_dmabuf(&backend.renderer);
    data.backend = Backend::Drm(Box::new(backend));
    let handle = event_loop.handle();

    // Vblank: o quadro foi para a tela; desenha o próximo se algo mudou.
    handle.insert_source(drm_notifier, |event, _, data| {
        let Backend::Drm(drm) = &mut data.backend else {
            return;
        };
        match event {
            DrmEvent::VBlank(crtc) => {
                if let Some(head) = drm.heads.iter_mut().find(|h| h.crtc == crtc) {
                    if let Err(e) = head.compositor.frame_submitted() {
                        tracing::warn!("vblank: {e}");
                    }
                    head.waiting_vblank = false;
                }
                render(data);
            }
            DrmEvent::Error(e) => tracing::warn!("DRM error: {e}"),
        }
    })?;

    // Teclado, mouse e touchpad.
    let mut libinput_context =
        Libinput::new_with_udev::<LibinputSessionInterface<LibSeatSession>>(session.clone().into());
    libinput_context
        .udev_assign_seat(&seat)
        .map_err(|_| "libinput: cannot use the seat")?;
    let input = LibinputInputBackend::new(libinput_context.clone());
    handle.insert_source(input, |mut event, _, data| {
        if let Backend::Drm(drm) = &mut data.backend {
            match &mut event {
                InputEvent::DeviceAdded { device } => {
                    configure_device(device, &data.state.config);
                    tracing::info!("input device: {}", device.name());
                    drm.devices.push(device.clone());
                }
                InputEvent::DeviceRemoved { device } => drm.devices.retain(|d| d != device),
                _ => {}
            }
        }
        data.state.process_input_event(event);
        // Ctrl+Alt+F1..F12: troca de console.
        if let Some(vt) = data.state.vt_request.take()
            && let Backend::Drm(drm) = &mut data.backend
            && let Err(e) = drm.session.change_vt(vt)
        {
            tracing::warn!("switch to console {vt}: {e}");
        }
    })?;

    // Troca de console e volta: larga e retoma a placa e a entrada.
    handle.insert_source(notifier, move |event, _, data| {
        let Backend::Drm(drm) = &mut data.backend else {
            return;
        };
        match event {
            SessionEvent::PauseSession => {
                tracing::info!("session paused");
                libinput_context.suspend();
                // O Ctrl+Alt da troca de console é solto no outro console: sem isto,
                // ao voltar, o clover acharia que continuam apertados.
                data.state.release_all_keys();
                drm.drm.pause();
                drm.active = false;
            }
            SessionEvent::ActivateSession => {
                tracing::info!("session active again");
                if libinput_context.resume().is_err() {
                    tracing::warn!("libinput did not resume");
                }
                if let Err(e) = drm.drm.activate(false) {
                    tracing::warn!("graphics card did not resume: {e}");
                }
                drm.active = true;
                for head in &mut drm.heads {
                    head.waiting_vblank = false;
                    let _ = head.compositor.reset_state();
                }
                data.state.dirty = true;
                render(data);
            }
        }
    })?;

    // Monitor ligado ou desligado do cabo.
    let udev_backend = UdevBackend::new(&seat)?;
    handle.insert_source(udev_backend, |event, _, data| {
        if let UdevEvent::Changed { .. } = event
            && let Backend::Drm(drm) = &mut data.backend
        {
            drm.configure_outputs(&mut data.state);
            data.state.arrange();
            render(data);
        }
    })?;

    // Rede de segurança: se um vblank se perder, a tela não congela.
    handle.insert_source(Timer::from_duration(Duration::from_millis(500)), |_, _, data| {
        if let Backend::Drm(drm) = &mut data.backend
            && drm.active
        {
            for head in drm.heads.iter_mut() {
                if head.waiting_vblank && head.queued_at.elapsed() > VBLANK_LOST {
                    restart_head(head);
                }
            }
        }
        render(data);
        TimeoutAction::ToDuration(Duration::from_millis(500))
    })?;

    render(data);
    Ok(())
}

/// O `config.lua` mudou: monitores (liga/desliga, posição) e aparelhos de entrada.
pub fn config_changed(data: &mut CalloopData) {
    if let Backend::Drm(drm) = &mut data.backend {
        drm.apply_input_config(&data.state.config);
        drm.configure_outputs(&mut data.state);
    }
}

/// Espera máxima pelo vblank de um quadro (a 60 Hz ele vem em 16 ms; um segundo
/// inteiro só acontece quando o aviso do kernel se perdeu).
const VBLANK_LOST: Duration = Duration::from_secs(1);

/// Recomeça uma tela cujo vblank se perdeu. O quadro em voo é dado por apresentado
/// (`frame_submitted`): enquanto ele existe, o Smithay só guarda os próximos na fila,
/// sem mandá-los à placa, e a tela ficaria parada para sempre. Só pode ser chamado
/// depois de `VBLANK_LOST`: chamado com um quadro normal ainda em voo, ele força um
/// quadro inteiro e uma troca de modo do monitor à toa.
fn restart_head(head: &mut Head) {
    tracing::warn!("{}: vblank lost, restarting the output", head.name);
    if let Err(e) = head.compositor.frame_submitted() {
        tracing::warn!("{}: frame in flight: {e}", head.name);
    }
    head.waiting_vblank = false;
    if let Err(e) = head.compositor.reset_state() {
        tracing::warn!("{}: reset: {e}", head.name);
    }
}

/// Desliga o monitor: o `clear` do Smithay tira a imagem do conector (o monitor
/// entra em espera, como o DPMS).
fn power_off_head(head: &mut Head) {
    if let Err(e) = head.compositor.clear() {
        tracing::warn!("{}: power off: {e}", head.name);
    }
    head.waiting_vblank = false;
    head.powered_off = true;
}

/// Liga o monitor de novo: o próximo quadro é desenhado inteiro e reconfigura o modo.
fn power_on_head(head: &mut Head) {
    if let Err(e) = head.compositor.reset_state() {
        tracing::warn!("{}: power on: {e}", head.name);
    }
    head.powered_off = false;
}

/// Desenha um quadro em cada monitor que não está esperando o vblank.
pub fn render(data: &mut CalloopData) {
    let CalloopData { state, backend } = data;
    let Backend::Drm(drm) = backend else { return };
    if !drm.active || !state.dirty {
        return;
    }
    let DrmBackend { heads, renderer, .. } = &mut **drm;
    let mut all_drawn = true;
    for head in heads.iter_mut() {
        // Inatividade: desliga o monitor (e não desenha nada) até alguém mexer.
        if state.idle.screen_off {
            if !head.powered_off {
                power_off_head(head);
            }
            continue;
        }
        if head.powered_off {
            power_on_head(head);
        }
        if head.waiting_vblank {
            all_drawn = false;
            continue;
        }
        let elements = state.elements_for_output(renderer, &head.output, true);
        let clear = state.config.theme.colors.desktop.to_f32();
        match head
            .compositor
            .render_frame(renderer, &elements, clear, FrameFlags::DEFAULT)
        {
            Ok(result) => {
                if !result.is_empty {
                    match head.compositor.queue_frame(()) {
                        Ok(()) => {
                            head.waiting_vblank = true;
                            head.queued_at = Instant::now();
                        }
                        Err(e) => tracing::warn!("{}: queue frame: {e}", head.name),
                    }
                }
            }
            Err(e) => tracing::warn!("{}: render: {e}", head.name),
        }
        crate::render::send_frames(state, &head.output);
    }
    crate::capture::serve(state, renderer);
    if all_drawn {
        state.dirty = false;
    }
}
