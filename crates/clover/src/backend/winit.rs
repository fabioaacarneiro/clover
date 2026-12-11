//! Backend "aninhado": o clover roda numa janela dentro do desktop atual (para usar e
//! ver o clover durante o desenvolvimento). Testes automáticos usam o `headless`
//! (regra 17 do CONTEXT: nada aparece na tela de quem usa o computador).

use smithay::{
    backend::{
        renderer::{damage::OutputDamageTracker, gles::GlesRenderer},
        winit::{self, WinitEvent, WinitGraphicsBackend},
    },
    output::{Mode, Output, PhysicalProperties, Scale, Subpixel},
    reexports::{
        calloop::EventLoop,
        winit::{dpi::LogicalSize, window::WindowAttributes},
    },
    utils::{Rectangle, Transform},
};

use super::{Backend, CalloopData};

pub struct WinitBackend {
    pub backend: WinitGraphicsBackend<GlesRenderer>,
    pub output: Output,
    pub damage_tracker: OutputDamageTracker,
}

pub fn init(
    event_loop: &mut EventLoop<CalloopData>,
    data: &mut CalloopData,
) -> Result<(), Box<dyn std::error::Error>> {
    let attrs = WindowAttributes::default()
        .with_title("clover")
        .with_inner_size(LogicalSize::new(1280.0, 800.0));
    let (backend, winit) = winit::init_from_attributes::<GlesRenderer>(attrs)?;

    let mode = Mode {
        size: backend.window_size(),
        refresh: 60_000,
    };
    let output = Output::new(
        "WINIT-1".to_string(),
        PhysicalProperties {
            size: (0, 0).into(),
            subpixel: Subpixel::Unknown,
            make: "clover".into(),
            model: "Nested".into(),
        },
    );
    let _global = output.create_global::<crate::state::Clover>(&data.state.display_handle);
    let scale = backend.window().scale_factor();
    output.change_current_state(
        Some(mode),
        Some(Transform::Flipped180),
        Some(Scale::Fractional(scale)),
        Some((0, 0).into()),
    );
    output.set_preferred(mode);
    data.state.space.map_output(&output, (0, 0));
    data.state.write_outputs_info();

    let damage_tracker = OutputDamageTracker::from_output(&output);
    let mut backend = backend;
    data.state.start_dmabuf(backend.renderer());
    data.backend = Backend::Winit(Box::new(WinitBackend {
        backend,
        output,
        damage_tracker,
    }));

    event_loop
        .handle()
        .insert_source(winit, move |event, _, data| match event {
            WinitEvent::Resized { size, scale_factor } => {
                if let Backend::Winit(w) = &data.backend {
                    w.output.change_current_state(
                        Some(Mode {
                            size,
                            refresh: 60_000,
                        }),
                        None,
                        Some(Scale::Fractional(scale_factor)),
                        None,
                    );
                }
                data.state.theme_generation += 1;
                data.state.dirty = true;
            }
            WinitEvent::Input(event) => data.state.process_input_event(event),
            // Perdeu o foco (Alt+Tab ou um atalho do desktop por baixo): o "soltou"
            // das teclas não chega aqui; solta tudo para nenhuma ficar presa.
            WinitEvent::Focus(false) => data.state.release_all_keys(),
            WinitEvent::Redraw => render(data),
            WinitEvent::CloseRequested => data.state.loop_signal.stop(),
            _ => {}
        })?;
    Ok(())
}

/// Desenha um quadro na janela e avisa os apps.
pub fn render(data: &mut CalloopData) {
    let CalloopData { state, backend } = data;
    let Backend::Winit(wb) = backend else { return };
    let WinitBackend {
        backend,
        output,
        damage_tracker,
    } = &mut **wb;
    state.dirty = false;
    let age = backend.buffer_age().unwrap_or(0);
    let size = backend.window_size();
    let damage = {
        let (renderer, mut fb) = match backend.bind() {
            Ok(b) => b,
            Err(e) => {
                tracing::warn!("bind failed: {e:?}");
                return;
            }
        };
        let target = crate::render::Target {
            fb: &mut fb,
            damage_tracker,
            age,
            output,
            size,
            flipped: true,
            // Na janela, a seta é a do desktop por baixo.
            with_cursor: false,
        };
        crate::render::render_output(state, renderer, target)
    };
    let damage = damage.unwrap_or_else(|| vec![Rectangle::from_size(size)]);
    if !damage.is_empty()
        && let Err(e) = backend.submit(Some(&damage))
    {
        tracing::warn!("submit failed: {e:?}");
    }
    crate::capture::serve(state, backend.renderer());
    crate::render::send_frames(state, output);
}
