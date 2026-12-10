//! A janela Wayland que roda um app do clover (com o smithay-client-toolkit).
//!
//! O ciclo: chegam eventos (mouse, teclado, novo tamanho) → guardamos em `Input` →
//! desenhamos de novo: o `App::ui` descreve a tela numa lista (`DrawList`) → a placa
//! de vídeo desenha (`gpu.rs`, decisão D23). Sem placa (ou com `CLOVER_UI_SOFTWARE=1`),
//! o plano B: a lista é pintada no processador e copiada para um buffer de memória
//! compartilhada (`wl_shm`).
//!
//! A barra de título é a do clover (pedimos ao servidor), como nas outras janelas.
//!
//! Além da janela comum (`run`), um app pode abrir numa camada da tela (`run_layer`,
//! protocolo layer-shell): é assim que a área de trabalho (`clover-desktop`) fica
//! atrás de todas as janelas. O resto (desenho, teclado, mouse) é o mesmo.

use std::time::Duration;

use clover_config::{Color, Config, Theme};
use clover_draw::Pixmap;
use clover_draw::draw_list::DrawList;
use clover_draw::text::Text;
use smithay_client_toolkit::data_device_manager::{
    WritePipe, data_device::DataDeviceHandler, data_offer::DataOfferHandler, data_offer::DragOffer,
    data_source::DataSourceHandler,
};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_registry,
    output::{OutputHandler, OutputState},
    reexports::{
        calloop::{EventLoop, LoopHandle, ping::Ping},
        calloop_wayland_source::WaylandSource,
    },
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers, RawModifiers},
        pointer::{PointerEvent, PointerEventKind, PointerHandler},
    },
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
use wayland_client::protocol::{
    wl_data_device::WlDataDevice, wl_data_device_manager::DndAction, wl_data_source::WlDataSource,
};
use wayland_client::{
    Connection, QueueHandle,
    globals::registry_queue_init,
    protocol::{wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface},
};

use crate::clipboard::{Clipboard, Pasted};
use crate::input::{ButtonEvent, Input, Key, KeyPress, MouseButton, TextEdit};
use crate::primary::Primary;
use crate::ui::{Memory, Ui};
use smithay_client_toolkit::primary_selection::{
    device::PrimarySelectionDeviceHandler, selection::PrimarySelectionSourceHandler,
};
use smithay_client_toolkit::reexports::protocols::wp::primary_selection::zv1::client::{
    zwp_primary_selection_device_v1::ZwpPrimarySelectionDeviceV1,
    zwp_primary_selection_source_v1::ZwpPrimarySelectionSourceV1,
};

/// Um app do clover: diz o título e descreve a tela a cada desenho.
pub trait App {
    fn title(&self) -> String;
    /// Nome do app para o clover (o nome do arquivo `.desktop`, ex.: `clover-settings`).
    fn app_id(&self) -> String;
    /// Tamanho inicial da janela (pontos).
    fn size(&self) -> (u32, u32) {
        (900, 600)
    }
    /// Descreve a tela (chamado a cada desenho).
    fn ui(&mut self, ui: &mut Ui);
    /// Chamado várias vezes por segundo: devolve `true` se algo mudou por fora (ex.: um
    /// trabalho em segundo plano terminou) e a tela precisa ser desenhada de novo.
    fn tick(&mut self) -> bool {
        false
    }
    /// Recebe, uma vez, o [`Waker`] da janela (para quem trabalha em outra thread).
    fn set_waker(&mut self, _waker: Waker) {}
    /// A cor que pinta a tela antes do `ui`. Por padrão, o fundo das janelas do tema;
    /// `None` deixa transparente o que o `ui` não desenhar (a área de trabalho, que
    /// mostra o papel de parede por trás).
    fn clear_color(&self, theme: &Theme) -> Option<Color> {
        Some(theme.colors.window)
    }
}

/// Onde o app aparece: numa janela comum ou numa camada da tela (layer-shell).
enum Surface {
    Window(Window),
    Layer(LayerSurface),
}

impl Surface {
    fn wl_surface(&self) -> &wl_surface::WlSurface {
        match self {
            Surface::Window(window) => window.wl_surface(),
            Surface::Layer(layer) => layer.wl_surface(),
        }
    }

    fn commit(&self) {
        match self {
            Surface::Window(window) => window.commit(),
            Surface::Layer(layer) => layer.commit(),
        }
    }

    /// Só janelas têm título (uma camada não aparece no painel).
    fn set_title(&self, title: String) {
        if let Surface::Window(window) = self {
            window.set_title(title);
        }
    }
}

/// Como abrir um app numa camada da tela (`run_layer`).
pub struct LayerOptions {
    /// Nome do monitor (ex.: `HDMI-A-1`); `None` = o clover escolhe.
    pub output: Option<String>,
    /// Nome da camada para o clover (aparece no log), ex.: `clover-desktop`.
    pub namespace: String,
}

/// Acorda a janela de outra thread (ex.: chegou a saída do programa no terminal):
/// o `App::tick` roda logo em seguida, sem esperar o próximo ciclo (até 100 ms).
#[derive(Clone)]
pub struct Waker(Ping);

impl Waker {
    pub fn wake(&self) {
        self.0.ping();
    }
}

/// Abre a janela e roda o app até ela ser fechada.
pub fn run(app: impl App + 'static) -> Result<(), Box<dyn std::error::Error>> {
    let wayland = Wayland::connect()?;
    let xdg_shell = XdgShell::bind(&wayland.globals, &wayland.qh)?;
    let surface = wayland.compositor.create_surface(&wayland.qh);
    let window = xdg_shell.create_window(surface, WindowDecorations::RequestServer, &wayland.qh);
    window.set_title(app.title());
    window.set_app_id(app.app_id());
    window.set_min_size(Some((320, 240)));
    window.commit();
    run_surface(wayland, Surface::Window(window), Box::new(app))
}

/// Abre o app na camada de fundo da tela (atrás de todas as janelas), cobrindo o
/// monitor inteiro, e roda até o clover fechar a camada.
pub fn run_layer(app: impl App + 'static, options: LayerOptions) -> Result<(), Box<dyn std::error::Error>> {
    let wayland = Wayland::connect()?;
    let layer_shell = LayerShell::bind(&wayland.globals, &wayland.qh)?;
    // Os nomes dos monitores só chegam depois de idas e voltas ao servidor; numa fila
    // à parte, porque o estado do app (`Runner`) ainda não existe. A fila fica viva
    // enquanto o app roda (o monitor escolhido pertence a ela).
    let mut outputs_queue = wayland.conn.new_event_queue::<OutputsOnly>();
    let mut outputs = OutputsOnly(OutputState::new(&wayland.globals, &outputs_queue.handle()));
    outputs_queue.roundtrip(&mut outputs)?;
    outputs_queue.roundtrip(&mut outputs)?;
    let output = options
        .output
        .as_deref()
        .and_then(|name| output_by_name(&outputs.0, name));
    let surface = wayland.compositor.create_surface(&wayland.qh);
    let layer = layer_shell.create_layer_surface(
        &wayland.qh,
        surface,
        Layer::Background,
        Some(options.namespace),
        output.as_ref(),
    );
    layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
    // −1: a camada ocupa o monitor inteiro, sem respeitar a área do painel.
    layer.set_exclusive_zone(-1);
    // O teclado só quando o usuário clica nela (para F2, Delete, Ctrl+C...).
    layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
    layer.commit();
    let result = run_surface(wayland, Surface::Layer(layer), Box::new(app));
    drop(outputs_queue);
    result
}

/// O estado da fila que só descobre os monitores (veja `run_layer`).
struct OutputsOnly(OutputState);

impl OutputHandler for OutputsOnly {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.0
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

smithay_client_toolkit::delegate_dispatch2!(OutputsOnly);

/// O monitor com este nome (o `wl_output` informa o nome desde a versão 4).
fn output_by_name(outputs: &OutputState, name: &str) -> Option<wl_output::WlOutput> {
    for output in outputs.outputs() {
        let info = outputs.info(&output)?;
        if info.name.as_deref() == Some(name) {
            return Some(output);
        }
    }
    eprintln!("clover-ui: no output named {name}, letting the compositor choose");
    None
}

/// A conexão com o clover e os objetos básicos, antes de existir uma superfície.
struct Wayland {
    conn: Connection,
    globals: wayland_client::globals::GlobalList,
    queue: wayland_client::EventQueue<Runner>,
    qh: QueueHandle<Runner>,
    compositor: CompositorState,
    seat_state: SeatState,
    clipboard: Clipboard,
    primary: Primary,
}

impl Wayland {
    fn connect() -> Result<Wayland, Box<dyn std::error::Error>> {
        let conn = Connection::connect_to_env()?;
        let (globals, queue) = registry_queue_init(&conn)?;
        let qh = queue.handle();
        let compositor = CompositorState::bind(&globals, &qh)?;
        // A área de transferência antes da janela: o clover só oferece o que foi
        // copiado quando o foco muda, então o "aparelho" de colar tem que existir
        // antes de a janela aparecer (e ganhar o foco).
        let seat_state = SeatState::new(&globals, &qh);
        let mut clipboard = Clipboard::new(&globals, &qh);
        let mut primary = Primary::new(&globals, &qh);
        for seat in seat_state.seats() {
            clipboard.add_seat(&qh, &seat);
            primary.add_seat(&qh, &seat);
        }
        Ok(Wayland {
            conn,
            globals,
            queue,
            qh,
            compositor,
            seat_state,
            clipboard,
            primary,
        })
    }
}

/// Roda o laço de eventos com a superfície já criada (janela ou camada).
fn run_surface(
    wayland: Wayland,
    surface: Surface,
    app: Box<dyn App>,
) -> Result<(), Box<dyn std::error::Error>> {
    let Wayland {
        conn,
        globals,
        queue,
        qh,
        compositor: _,
        seat_state,
        clipboard,
        primary,
    } = wayland;
    let mut event_loop: EventLoop<Runner> = EventLoop::try_new()?;
    WaylandSource::new(conn.clone(), queue)
        .insert(event_loop.handle())
        .map_err(|e| e.error)?;
    let shm = Shm::bind(&globals, &qh)?;

    let (width, height) = app.size();
    let title = app.title();
    let (ping, ping_source) = smithay_client_toolkit::reexports::calloop::ping::make_ping()?;
    let pool = SlotPool::new((width * height * 4) as usize, &shm)?;
    // Antes do primeiro desenho: o clover manda a escala ao criar o objeto.
    let fractional = crate::fractional::Fractional::new(&globals, &qh, surface.wl_surface());
    let mut runner = Runner {
        registry_state: RegistryState::new(&globals),
        seat_state,
        output_state: OutputState::new(&globals, &qh),
        shm,
        pool,
        surface,
        loop_handle: event_loop.handle(),
        keyboard: None,
        pointer: None,
        width,
        height,
        scale: 1,
        fractional,
        fractional_scale: None,
        configured: false,
        needs_redraw: true,
        exit: false,
        title,
        logo_held: false,
        clipboard,
        primary,
        qh: qh.clone(),
        ping: ping.clone(),
        last_serial: 0,
        input: Input::default(),
        memory: Memory::default(),
        text: Text::new(),
        conn: conn.clone(),
        gpu: None,
        gpu_failed: false,
        config: Config::load(),
        app,
    };
    watch_theme(&event_loop);
    // O acordador: o `ping` só faz o `dispatch` voltar; quem trabalha é o `tick`.
    event_loop
        .handle()
        .insert_source(ping_source, |_, _, _| {})
        .map_err(|e| e.error)?;
    runner.app.set_waker(Waker(ping));
    while !runner.exit {
        event_loop.dispatch(Duration::from_millis(100), &mut runner)?;
        if runner.app.tick() {
            runner.needs_redraw = true;
        }
        // Texto colado que chegou: vai para o próximo quadro.
        if let Ok(pasted) = runner.clipboard.pasted.try_recv() {
            match pasted {
                Pasted::Text(text) => runner.input.pasted = Some(text),
                Pasted::Files(list) => runner.input.pasted_files = Some(list),
            }
            runner.needs_redraw = true;
        }
        // A seleção do botão do meio que chegou: vai para o próximo quadro.
        if let Ok(text) = runner.primary.pasted.try_recv() {
            runner.input.primary_pasted = Some(text);
            runner.needs_redraw = true;
        }
        // Arquivos soltos por outro app: vão para o próximo quadro.
        if let Ok(dropped) = runner.clipboard.dnd.dropped.try_recv() {
            runner.input.dropped_files = Some(dropped);
            runner.clipboard.finish_drop();
            runner.needs_redraw = true;
        }
        if runner.needs_redraw && runner.configured {
            runner.draw();
        }
        runner.update_title();
    }
    Ok(())
}

/// Pinta o fundo (se o app tiver um) e deixa o app descrever a tela.
fn paint_app(app: &mut dyn App, ui: &mut Ui, theme: &Theme) {
    if let Some(color) = app.clear_color(theme) {
        ui.fill_background(color);
    }
    app.ui(ui);
}

/// A data e o tamanho de um arquivo (para saber se mudou).
fn file_stamp(path: &std::path::Path) -> Option<(std::time::SystemTime, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

/// Relê o tema quando o `config.lua` ou o `settings.lua` mudam (uma checagem por
/// segundo): todos os apps do clover acompanham as cores na hora.
fn watch_theme(event_loop: &EventLoop<Runner>) {
    use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
    let Some(config) = Config::default_path() else {
        return;
    };
    let settings = clover_config::settings::settings_path(&config);
    let stamps = move || (file_stamp(&config), file_stamp(&settings));
    let mut last = stamps();
    let timer = Timer::from_duration(Duration::from_secs(1));
    let _ = event_loop
        .handle()
        .insert_source(timer, move |_, _, runner: &mut Runner| {
            let now = stamps();
            if now != last {
                last = now;
                runner.config = Config::load();
                runner.needs_redraw = true;
            }
            TimeoutAction::ToDuration(Duration::from_secs(1))
        });
}

/// O estado da janela enquanto o app roda.
pub(crate) struct Runner {
    registry_state: RegistryState,
    seat_state: SeatState,
    output_state: OutputState,
    shm: Shm,
    pool: SlotPool,
    surface: Surface,
    loop_handle: LoopHandle<'static, Runner>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    /// Tamanho em pontos e a escala (inteira) da tela.
    width: u32,
    height: u32,
    scale: i32,
    /// Escala fracionária (`fractional.rs`): os objetos do protocolo (sem eles, `None`)
    /// e a escala preferida que o clover mandou.
    fractional: Option<crate::fractional::Fractional>,
    fractional_scale: Option<f64>,
    configured: bool,
    needs_redraw: bool,
    exit: bool,
    /// O título que a janela tem agora (o app pode mudar, como o terminal).
    title: String,
    logo_held: bool,
    clipboard: Clipboard,
    /// A seleção do botão do meio (`primary.rs`).
    primary: Primary,
    qh: QueueHandle<Runner>,
    /// Acorda o laço (quando um texto colado termina de chegar).
    ping: Ping,
    /// Número do último evento do usuário (o Wayland pede para copiar).
    last_serial: u32,
    input: Input,
    memory: Memory,
    text: Text,
    /// A conexão (o EGL precisa dela) e o desenhista da placa, quando ligado.
    conn: Connection,
    gpu: Option<crate::gpu::Gpu>,
    /// A placa falhou uma vez: fica no processador.
    gpu_failed: bool,
    config: Config,
    app: Box<dyn App>,
}

impl Runner {
    /// Desenha a tela inteira e entrega ao clover.
    fn draw(&mut self) {
        self.needs_redraw = false;
        let (scale, w, h) = self.frame_size();
        let mut list = DrawList::new(w as u32, h as u32);
        let theme = self.config.theme.clone();
        {
            let mut ui = Ui::new(
                &mut list,
                &mut self.text,
                &theme,
                &self.input,
                &mut self.memory,
                scale,
            );
            paint_app(self.app.as_mut(), &mut ui, &theme);
            ui.finish();
        }
        // Uma tecla pode ter mudado algo já desenhado (Enter fechando uma caixa de
        // diálogo, um atalho): como no clique, mais um desenho logo em seguida.
        let had_keys = !self.input.key_presses.is_empty();
        self.input.end_frame();
        self.clipboard_requests();
        // Um clique mudou algo já desenhado: desenha de novo (sem entrada nova).
        if std::mem::take(&mut self.memory.repaint) || had_keys {
            self.needs_redraw = true;
        }
        self.present(&list, w, h);
    }

    /// A escala do desenho e o tamanho da imagem em pixels da tela. Com a escala
    /// fracionária (`fractional.rs`), o tamanho exato (125%: 800×600 → 1000×750);
    /// sem ela, a escala inteira.
    fn frame_size(&self) -> (f64, i32, i32) {
        if let (Some(scale), Some(_)) = (self.fractional_scale, &self.fractional) {
            let (w, h) = crate::fractional::physical_size(self.width, self.height, scale);
            return (scale, w, h);
        }
        let scale = self.scale.max(1);
        (
            scale as f64,
            self.width as i32 * scale,
            self.height as i32 * scale,
        )
    }

    /// Diz ao clover como encaixar a imagem: pelo `viewport` (escala fracionária) ou
    /// pela escala inteira da imagem.
    fn set_surface_scale(&self) {
        let surface = self.surface.wl_surface();
        match (&self.fractional, self.fractional_scale) {
            (Some(fractional), Some(_)) => {
                surface.set_buffer_scale(1);
                fractional.set_logical_size(self.width as i32, self.height as i32);
            }
            _ => surface.set_buffer_scale(self.scale.max(1)),
        }
    }

    /// A escala preferida chegou (`fractional.rs`): desenha de novo nela.
    pub(crate) fn set_fractional_scale(&mut self, scale: f64) {
        if self.fractional_scale != Some(scale) {
            self.fractional_scale = Some(scale);
            self.needs_redraw = true;
        }
    }

    /// Entrega o quadro ao clover: pela placa de vídeo; sem ela, desenhado no
    /// processador e copiado para a memória compartilhada (`wl_shm`).
    fn present(&mut self, list: &DrawList, w: i32, h: i32) {
        self.set_surface_scale();
        if self.start_gpu(w, h)
            && let Some(gpu) = self.gpu.as_mut()
        {
            match gpu.render(list, &mut self.text) {
                Ok(()) => return,
                Err(e) => {
                    eprintln!("clover-ui: GPU drawing failed, using the CPU ({e})");
                    self.gpu = None;
                    self.gpu_failed = true;
                }
            }
        }
        let Some(mut pm) = Pixmap::new(w as u32, h as u32) else {
            return;
        };
        list.paint(&mut pm, &mut self.text);

        let Ok((buffer, canvas)) = self.pool.create_buffer(w, h, w * 4, wl_shm::Format::Argb8888) else {
            return;
        };
        // tiny-skia: R, G, B, A na memória; Wayland ARGB8888: B, G, R, A.
        let (dst_pixels, _) = canvas.as_chunks_mut::<4>();
        let (src_pixels, _) = pm.data().as_chunks::<4>();
        for (dst, src) in dst_pixels.iter_mut().zip(src_pixels) {
            *dst = [src[2], src[1], src[0], src[3]];
        }
        let surface = self.surface.wl_surface();
        surface.damage_buffer(0, 0, w, h);
        if buffer.attach_to(surface).is_ok() {
            self.surface.commit();
        }
    }

    /// Liga o desenho pela placa na primeira vez. `false` = fica no processador.
    fn start_gpu(&mut self, w: i32, h: i32) -> bool {
        if self.gpu.is_some() {
            return true;
        }
        let software = std::env::var("CLOVER_UI_SOFTWARE").is_ok_and(|v| v == "1");
        if self.gpu_failed || software {
            return false;
        }
        match crate::gpu::Gpu::new(&self.conn, self.surface.wl_surface(), w, h) {
            Ok(gpu) => {
                eprintln!("clover-ui: drawing on the GPU");
                self.gpu = Some(gpu);
                true
            }
            Err(e) => {
                eprintln!("clover-ui: no GPU drawing, using the CPU ({e})");
                self.gpu_failed = true;
                false
            }
        }
    }

    /// O app pediu para copiar, colar ou arrastar arquivos neste quadro.
    fn clipboard_requests(&mut self) {
        if let Some(paths) = self.memory.drag_request.take() {
            let surface = self.surface.wl_surface().clone();
            self.clipboard
                .start_drag(&self.qh, paths, &surface, self.last_serial);
        }
        if let Some(request) = self.memory.copy_request.take() {
            self.clipboard.copy(&self.qh, request, self.last_serial);
        }
        if let Some(request) = self.memory.paste_request.take() {
            let ping = self.ping.clone();
            self.clipboard.paste(request, move || ping.ping());
        }
        self.primary_requests();
    }

    /// O app publicou uma seleção ou pediu a do botão do meio neste quadro. Nada
    /// acontece com `general.primary_selection = false`.
    fn primary_requests(&mut self) {
        let text = self.memory.primary_request.take();
        let paste = std::mem::take(&mut self.memory.primary_paste_request);
        if !self.config.general.primary_selection {
            return;
        }
        if let Some(text) = text {
            self.primary.set(&self.qh, text, self.last_serial);
        }
        if paste {
            let ping = self.ping.clone();
            self.primary.paste(move || ping.ping());
        }
    }

    fn update_title(&mut self) {
        let title = self.app.title();
        if title != self.title {
            self.surface.set_title(title.clone());
            self.title = title;
        }
    }

    fn key(&mut self, event: &KeyEvent) {
        self.input.key_presses.push(KeyPress {
            keysym: event.keysym.raw(),
            text: event.utf8.clone(),
            ctrl: self.input.ctrl,
            shift: self.input.shift,
            alt: self.input.alt,
            logo: self.logo_held,
        });
        let key = match event.keysym {
            Keysym::BackSpace => Some(Key::Backspace),
            Keysym::Delete => Some(Key::Delete),
            Keysym::Return | Keysym::KP_Enter => Some(Key::Enter),
            Keysym::Escape => Some(Key::Escape),
            Keysym::Tab => Some(Key::Tab),
            Keysym::Left => Some(Key::Left),
            Keysym::Right => Some(Key::Right),
            Keysym::Up => Some(Key::Up),
            Keysym::Down => Some(Key::Down),
            Keysym::Home => Some(Key::Home),
            Keysym::End => Some(Key::End),
            Keysym::F2 => Some(Key::F2),
            _ => None,
        };
        if key == Some(Key::Backspace) {
            self.input.typing.push(TextEdit::Backspace);
        }
        match key {
            Some(k) => self.input.keys.push(k),
            None => {
                // Texto digitado (Ctrl+letra é atalho, não texto).
                if let Some(text) = &event.utf8
                    && !self.input.ctrl
                {
                    self.input.typing.push(TextEdit::Insert(text.clone()));
                }
            }
        }
        self.needs_redraw = true;
    }
}

impl CompositorHandler for Runner {
    fn scale_factor_changed(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_surface::WlSurface,
        factor: i32,
    ) {
        self.scale = factor.max(1);
        self.needs_redraw = true;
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

impl OutputHandler for Runner {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }
    fn new_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_output::WlOutput) {}
}

impl WindowHandler for Runner {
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
        self.configured = true;
        self.needs_redraw = true;
    }
}

impl LayerShellHandler for Runner {
    /// O clover fechou a camada (ex.: o monitor saiu): o app termina.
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
        // Zero = "escolha você"; com as quatro bordas presas vem o tamanho do monitor.
        if cfg.new_size.0 > 0 {
            self.width = cfg.new_size.0;
        }
        if cfg.new_size.1 > 0 {
            self.height = cfg.new_size.1;
        }
        self.configured = true;
        self.needs_redraw = true;
    }
}

impl SeatHandler for Runner {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seat_state
    }
    fn new_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}

    fn new_capability(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        seat: wl_seat::WlSeat,
        capability: Capability,
    ) {
        self.clipboard.add_seat(qh, &seat);
        self.primary.add_seat(qh, &seat);
        if capability == Capability::Keyboard && self.keyboard.is_none() {
            // Tecla segurada repete (o mesmo que apertar de novo).
            let repeat = Box::new(
                |runner: &mut Runner, _: &wl_keyboard::WlKeyboard, event: KeyEvent| runner.key(&event),
            );
            let keyboard =
                self.seat_state
                    .get_keyboard_with_repeat(qh, &seat, None, self.loop_handle.clone(), repeat);
            self.keyboard = keyboard.ok();
        }
        if capability == Capability::Pointer && self.pointer.is_none() {
            self.pointer = self.seat_state.get_pointer(qh, &seat).ok();
        }
    }

    fn remove_capability(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: wl_seat::WlSeat,
        capability: Capability,
    ) {
        if capability == Capability::Keyboard
            && let Some(k) = self.keyboard.take()
        {
            k.release();
        }
        if capability == Capability::Pointer
            && let Some(p) = self.pointer.take()
        {
            p.release();
        }
    }

    fn remove_seat(&mut self, _: &Connection, _: &QueueHandle<Self>, _: wl_seat::WlSeat) {}
}

impl KeyboardHandler for Runner {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.input.focused = true;
        self.input.focus_changed = true;
        self.needs_redraw = true;
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
        self.input.focused = false;
        self.input.focus_changed = true;
        self.needs_redraw = true;
    }

    fn press_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        serial: u32,
        event: KeyEvent,
    ) {
        self.last_serial = serial;
        self.key(&event);
    }

    fn repeat_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        self.key(&event);
    }

    fn release_key(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        modifiers: Modifiers,
        _: RawModifiers,
        _: u32,
    ) {
        self.input.ctrl = modifiers.ctrl;
        self.input.shift = modifiers.shift;
        self.input.alt = modifiers.alt;
        self.logo_held = modifiers.logo;
    }
}

impl PointerHandler for Runner {
    fn pointer_frame(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_pointer::WlPointer,
        events: &[PointerEvent],
    ) {
        const BTN_LEFT: u32 = 0x110;
        for event in events {
            self.button_event(&event.kind);
            let pos = (event.position.0 as f32, event.position.1 as f32);
            match event.kind {
                PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                    self.input.pointer = Some(pos)
                }
                PointerEventKind::Leave { .. } => self.input.pointer = None,
                PointerEventKind::Press { button: BTN_LEFT, .. } => {
                    self.input.pointer = Some(pos);
                    self.input.pressed = true;
                    self.input.button_down = true;
                }
                PointerEventKind::Release { button: BTN_LEFT, .. } => {
                    self.input.pointer = Some(pos);
                    self.input.released = true;
                    self.input.button_down = false;
                }
                PointerEventKind::Axis { vertical, .. } => self.input.scroll += vertical.absolute as f32,
                _ => {}
            }
        }
        self.needs_redraw = true;
    }
}

impl Runner {
    /// Guarda os botões apertados e soltos (todos: o terminal usa o do meio e o direito).
    fn button_event(&mut self, kind: &PointerEventKind) {
        let (button, pressed) = match kind {
            PointerEventKind::Press { button, serial, .. } => {
                self.last_serial = *serial;
                (*button, true)
            }
            PointerEventKind::Release { button, .. } => (*button, false),
            _ => return,
        };
        // Códigos do Linux (`linux/input-event-codes.h`).
        let button = match button {
            0x110 => MouseButton::Left,
            0x111 => MouseButton::Right,
            0x112 => MouseButton::Middle,
            _ => return,
        };
        self.input.buttons.push(ButtonEvent { button, pressed });
    }
}

impl ShmHandler for Runner {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}

// Área de transferência e arrastar e soltar entre apps (`clipboard.rs`, `dnd.rs`).
impl DataDeviceHandler for Runner {
    /// Um arrasto entrou na janela: aceita se trouxer arquivos.
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &WlDataDevice,
        x: f64,
        y: f64,
        _: &wl_surface::WlSurface,
    ) {
        if self.clipboard.drag_entered() {
            self.input.drag_over = true;
            self.input.pointer = Some((x as f32, y as f32));
            self.needs_redraw = true;
        }
    }
    fn leave(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        if self.input.drag_over {
            self.input.drag_over = false;
            self.input.pointer = None;
            self.needs_redraw = true;
        }
    }
    /// O arrasto andou por cima da janela: o "mouse" dos widgets segue.
    fn motion(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice, x: f64, y: f64) {
        if self.input.drag_over {
            self.input.pointer = Some((x as f32, y as f32));
            self.needs_redraw = true;
        }
    }
    /// Outro app copiou algo (o texto só é lido quando o app pedir para colar).
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {}
    /// Soltou aqui: lê a lista de arquivos (chega num quadro seguinte).
    fn drop_performed(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataDevice) {
        if !self.input.drag_over {
            return;
        }
        let at = self.input.pointer.unwrap_or((0.0, 0.0));
        let ping = self.ping.clone();
        self.clipboard.dropped_here(at, move || ping.ping());
        self.input.drag_over = false;
        self.needs_redraw = true;
    }
}

impl DataOfferHandler for Runner {
    fn source_actions(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
    fn selected_action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &mut DragOffer, _: DndAction) {}
}

impl DataSourceHandler for Runner {
    fn accept_mime(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: Option<String>) {}
    /// Outro app quer colar o que copiamos.
    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        source: &WlDataSource,
        mime: String,
        pipe: WritePipe,
    ) {
        if self.clipboard.is_drag_source(source) {
            self.clipboard.send_drag(pipe);
        } else {
            self.clipboard.send(&mime, pipe);
        }
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.clipboard.is_drag_source(source) {
            self.clipboard.drag_ended();
        } else {
            self.clipboard.cancelled(source);
        }
    }
    fn dnd_dropped(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource) {}
    /// O outro app terminou de receber o nosso arrasto.
    fn dnd_finished(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &WlDataSource) {
        if self.clipboard.is_drag_source(source) {
            self.clipboard.drag_ended();
        }
    }
    fn action(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &WlDataSource, _: DndAction) {}
}

delegate_registry!(Runner);

// A seleção do botão do meio (`primary.rs`).
impl PrimarySelectionDeviceHandler for Runner {
    // Outro app selecionou algo: nada a fazer agora (só lemos no clique do meio).
    fn selection(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &ZwpPrimarySelectionDeviceV1) {}
}

impl PrimarySelectionSourceHandler for Runner {
    fn send_request(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &ZwpPrimarySelectionSourceV1,
        _mime: String,
        pipe: WritePipe,
    ) {
        self.primary.send(pipe);
    }
    fn cancelled(&mut self, _: &Connection, _: &QueueHandle<Self>, source: &ZwpPrimarySelectionSourceV1) {
        self.primary.cancelled(source);
    }
}

impl ProvidesRegistryState for Runner {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry_state
    }
    registry_handlers![OutputState, SeatState];
}

smithay_client_toolkit::delegate_dispatch2!(Runner);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::Rect;

    /// Um app de teste: um quadrado vermelho em (10, 10); `transparent` escolhe o fundo.
    struct Square {
        transparent: bool,
    }

    impl App for Square {
        fn title(&self) -> String {
            "test".into()
        }
        fn app_id(&self) -> String {
            "test".into()
        }
        fn ui(&mut self, ui: &mut Ui) {
            ui.fill(Rect::new(10.0, 10.0, 20.0, 20.0), Color::rgb(255, 0, 0));
        }
        fn clear_color(&self, theme: &Theme) -> Option<Color> {
            if self.transparent {
                None
            } else {
                Some(theme.colors.window)
            }
        }
    }

    /// Desenha um quadro do app no processador (o plano B) e devolve os pixels.
    fn paint(app: &mut Square) -> Pixmap {
        let theme = Theme::default();
        let mut text = Text::new();
        let input = Input::default();
        let mut memory = Memory::default();
        let mut list = DrawList::new(60, 60);
        let mut ui = Ui::new(&mut list, &mut text, &theme, &input, &mut memory, 1.0);
        paint_app(app, &mut ui, &theme);
        ui.finish();
        let mut pm = Pixmap::new(60, 60).unwrap();
        list.paint(&mut pm, &mut text);
        pm
    }

    #[test]
    fn no_clear_color_leaves_the_rest_transparent() {
        let pm = paint(&mut Square { transparent: true });
        assert_eq!(clover_draw::pixel(&pm, 50, 50).unwrap().a, 0);
        assert_eq!(clover_draw::pixel(&pm, 15, 15).unwrap().r, 255);
    }

    #[test]
    fn default_clear_color_paints_the_window_color() {
        let pm = paint(&mut Square { transparent: false });
        assert_eq!(
            clover_draw::pixel(&pm, 50, 50),
            Some(Theme::default().colors.window)
        );
    }
}
