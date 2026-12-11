//! App de teste: uma janela de cor sólida que pede a barra de título do servidor.
//! Uso: clover-testclient [--title TEXTO] [--color RRGGBB] [--size LxA]
//!
//! Com `--layer CAMADA` (background, bottom, top, overlay) vira uma superfície do
//! layer-shell (como uma barra, um aviso ou um lançador), com:
//! `--anchor top,bottom,left,right` (as bordas onde prende), `--exclusive N` (pontos
//! reservados na borda: as janelas não ficam embaixo) e `--keyboard exclusive|on_demand`.
//!
//! Inatividade (ver `idle.rs`): `--inhibit-idle` pede a tela acesa; `--idle-notify MS`
//! escreve `idled`/`resumed` na saída padrão.
//!
//! Escala fracionária (ver `scale.rs`): `--report-scale ARQUIVO` escreve a escala
//! preferida recebida (em 1/120).
//!
//! Captura de tela (ver `screencopy.rs`, sem janela): `--screencopy X,Y,L,A --out ARQUIVO`.

mod idle;
mod scale;
mod screencopy;

use std::time::Duration;

use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{calloop::EventLoop, calloop_wayland_source::WaylandSource},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
        xdg::{
            XdgShell,
            window::{Window, WindowConfigure, WindowDecorations, WindowHandler},
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_output, wl_shm, wl_surface},
};

/// A janela comum ou a superfície de camada.
enum Shell {
    Window(Window),
    Layer(LayerSurface),
}

impl Shell {
    fn wl_surface(&self) -> &wl_surface::WlSurface {
        match self {
            Shell::Window(w) => w.wl_surface(),
            Shell::Layer(l) => l.wl_surface(),
        }
    }

    fn commit(&self) {
        match self {
            Shell::Window(w) => w.commit(),
            Shell::Layer(l) => l.commit(),
        }
    }
}

pub struct App {
    registry_state: RegistryState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    shell: Shell,
    width: u32,
    height: u32,
    color: u32,
    exit: bool,
}

fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter()
        .position(|a| a == name)
        .and_then(|i| args.get(i + 1).cloned())
}

fn main() {
    if let Some(spec) = arg("--screencopy") {
        let out = arg("--out").unwrap_or_else(|| "screencopy.txt".into());
        screencopy::run(&spec, out.into());
        return;
    }
    let conn = Connection::connect_to_env().expect("sem compositor Wayland");
    let (globals, queue) = registry_queue_init(&conn).expect("registro Wayland");
    let qh = queue.handle();
    let mut event_loop: EventLoop<App> = EventLoop::try_new().expect("laço de eventos");
    WaylandSource::new(conn.clone(), queue)
        .insert(event_loop.handle())
        .expect("fonte Wayland");

    let compositor = CompositorState::bind(&globals, &qh).expect("wl_compositor");
    let xdg_shell = XdgShell::bind(&globals, &qh).expect("xdg_wm_base");
    let shm = Shm::bind(&globals, &qh).expect("wl_shm");

    let (w, h) = arg("--size")
        .and_then(|s| {
            let (w, h) = s.split_once('x')?;
            Some((w.parse().ok()?, h.parse().ok()?))
        })
        .unwrap_or((400, 300));
    let color = arg("--color")
        .and_then(|c| u32::from_str_radix(&c, 16).ok())
        .unwrap_or(0x2B2B2B);

    let surface = compositor.create_surface(&qh);
    let shell = match arg("--layer") {
        Some(layer) => {
            let layer_shell = LayerShell::bind(&globals, &qh).expect("zwlr_layer_shell_v1");
            Shell::Layer(make_layer(&layer_shell, &qh, surface, &layer, (w, h)))
        }
        None => {
            let window = xdg_shell.create_window(surface, WindowDecorations::RequestServer, &qh);
            window.set_title(arg("--title").unwrap_or_else(|| "clover test window".into()));
            window.set_app_id("clover-testclient");
            Shell::Window(window)
        }
    };
    // Antes do primeiro commit: o clover já manda a escala ao criar o objeto.
    let _scale =
        arg("--report-scale").map(|path| scale::report(&globals, &qh, shell.wl_surface(), path.into()));
    shell.commit();
    // Guardados até o fim: soltar o objeto não o destrói, mas deixa claro que vivem
    // enquanto o app vive.
    let _inhibitor = std::env::args()
        .any(|a| a == "--inhibit-idle")
        .then(|| idle::inhibit(&globals, &qh, shell.wl_surface()));
    let _notification = arg("--idle-notify")
        .and_then(|ms| ms.parse().ok())
        .map(|ms| idle::notify(&globals, &qh, ms));

    let pool = SlotPool::new((w * h * 4) as usize, &shm).expect("pool de memória");
    let mut app = App {
        registry_state: RegistryState::new(&globals),
        output_state: OutputState::new(&globals, &qh),
        shm,
        pool,
        shell,
        width: w,
        height: h,
        color,
        exit: false,
    };
    while !app.exit {
        event_loop
            .dispatch(Duration::from_millis(100), &mut app)
            .expect("dispatch");
    }
}

/// Cria a superfície de camada com as opções da linha de comando.
fn make_layer(
    layer_shell: &LayerShell,
    qh: &QueueHandle<App>,
    surface: wl_surface::WlSurface,
    name: &str,
    size: (u32, u32),
) -> LayerSurface {
    let layer = match name {
        "background" => Layer::Background,
        "bottom" => Layer::Bottom,
        "overlay" => Layer::Overlay,
        _ => Layer::Top,
    };
    let surface = layer_shell.create_layer_surface(qh, surface, layer, Some("clover-test"), None);
    let mut anchor = Anchor::empty();
    for side in arg("--anchor").unwrap_or_default().split(',') {
        anchor |= match side {
            "top" => Anchor::TOP,
            "bottom" => Anchor::BOTTOM,
            "left" => Anchor::LEFT,
            "right" => Anchor::RIGHT,
            _ => Anchor::empty(),
        };
    }
    surface.set_anchor(anchor);
    // Presa a duas bordas opostas, a largura (ou altura) é a do monitor: pede 0.
    let width = if anchor.contains(Anchor::LEFT | Anchor::RIGHT) {
        0
    } else {
        size.0
    };
    let height = if anchor.contains(Anchor::TOP | Anchor::BOTTOM) {
        0
    } else {
        size.1
    };
    surface.set_size(width, height);
    if let Some(zone) = arg("--exclusive").and_then(|z| z.parse().ok()) {
        surface.set_exclusive_zone(zone);
    }
    let keyboard = match arg("--keyboard").as_deref() {
        Some("exclusive") => KeyboardInteractivity::Exclusive,
        Some("on_demand") => KeyboardInteractivity::OnDemand,
        _ => KeyboardInteractivity::None,
    };
    surface.set_keyboard_interactivity(keyboard);
    surface
}

impl App {
    fn draw(&mut self) {
        let (w, h) = (self.width as i32, self.height as i32);
        let Ok((buffer, canvas)) = self.pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888) else {
            return;
        };
        let px = (0xFF00_0000 | self.color).to_le_bytes();
        let (pixels, _) = canvas.as_chunks_mut::<4>();
        pixels.fill(px);
        let surface = self.shell.wl_surface();
        surface.damage_buffer(0, 0, w, h);
        if buffer.attach_to(surface).is_ok() {
            self.shell.commit();
        }
    }
}

impl CompositorHandler for App {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: i32,
    ) {
    }
    fn transform_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: wl_output::Transform,
    ) {
    }
    fn frame(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &wl_surface::WlSurface, _: u32) {}
    fn surface_enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
    fn surface_leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        _: &wl_output::WlOutput,
    ) {
    }
}

impl OutputHandler for App {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl WindowHandler for App {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.exit = true;
    }

    fn configure(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window, cfg: WindowConfigure, _: u32) {
        if let Some(w) = cfg.new_size.0 {
            self.width = w.get();
        }
        if let Some(h) = cfg.new_size.1 {
            self.height = h.get();
        }
        self.draw();
    }
}

impl LayerShellHandler for App {
    fn closed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &LayerSurface) {
        self.exit = true;
    }

    fn configure(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &LayerSurface,
        cfg: LayerSurfaceConfigure,
        _: u32,
    ) {
        // Zero: o tamanho fica com o app (o que ele pediu).
        if cfg.new_size.0 > 0 {
            self.width = cfg.new_size.0;
        }
        if cfg.new_size.1 > 0 {
            self.height = cfg.new_size.1;
        }
        self.draw();
    }
}

impl ShmHandler for App {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

delegate_registry!(App);

impl ProvidesRegistryState for App {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState];
}

smithay_client_toolkit::delegate_dispatch2!(App);
