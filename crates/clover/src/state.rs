//! Estado do compositor: protocolos, janelas, teclado/mouse e configuração.

use std::collections::HashSet;
use std::ffi::OsString;
use std::sync::Arc;
use std::time::Instant;

use clover_config::{Action, Config, KeyMode, WmMode};
use clover_draw::deco::Button;
use smithay::{
    desktop::{PopupManager, Space, Window},
    input::{Seat, SeatState, keyboard::XkbConfig},
    reexports::{
        calloop::{EventLoop, Interest, LoopSignal, Mode, PostAction, generic::Generic},
        wayland_server::{
            Display, DisplayHandle,
            backend::{ClientData, ClientId, DisconnectReason},
        },
    },
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER},
    wayland::{
        compositor::{CompositorClientState, CompositorState},
        output::OutputManagerState,
        selection::data_device::DataDeviceState,
        shell::{
            wlr_layer::WlrLayerShellState,
            xdg::{XdgShellState, decoration::XdgDecorationState},
        },
        shm::ShmState,
        socket::ListeningSocketSource,
        viewporter::ViewporterState,
    },
};

use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;

use crate::backend::CalloopData;
use crate::bindings::Bindings;
use crate::tiling::{Arrangement, Rect};
use crate::tiling_ops::TileTitle;
use crate::workspaces::Workspace;

pub struct Clover {
    pub start_time: Instant,
    pub display_handle: DisplayHandle,
    pub loop_signal: LoopSignal,
    pub socket_name: OsString,

    pub space: Space<Window>,
    pub popups: PopupManager,

    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    // Só precisa existir: enquanto este campo vive, o protocolo fica anunciado aos apps.
    #[allow(dead_code)]
    pub xdg_decoration_state: XdgDecorationState,
    /// Barras, avisos e lançadores de terceiros (ver `handlers/layer_shell.rs`).
    pub layer_shell_state: WlrLayerShellState,
    /// Apps que desenham na placa de vídeo (ver `handlers/dmabuf.rs`).
    pub dmabuf_state: smithay::wayland::dmabuf::DmabufState,
    pub dmabuf_global: Option<smithay::wayland::dmabuf::DmabufGlobal>,
    pub shm_state: ShmState,
    // Só precisa existir: enquanto este campo vive, o protocolo fica anunciado aos apps.
    #[allow(dead_code)]
    pub output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Clover>,
    pub data_device_state: DataDeviceState,
    // Só precisa existir: enquanto este campo vive, o protocolo fica anunciado aos apps.
    #[allow(dead_code)]
    pub viewporter_state: ViewporterState,
    /// A seleção do botão do meio (ver `handlers/mod.rs`).
    pub primary_selection_state: smithay::wayland::selection::primary_selection::PrimarySelectionState,
    /// Apps que pedem a tela acesa (idle-inhibit; ver `handlers/idle.rs`). Só
    /// guardado: o protocolo existe enquanto o estado existir.
    #[allow(dead_code)]
    pub idle_inhibit_state: smithay::wayland::idle_inhibit::IdleInhibitManagerState,
    /// Ativar janela (ver `handlers/xdg_activation.rs`) e os códigos já usados.
    pub xdg_activation_state: smithay::wayland::xdg_activation::XdgActivationState,
    pub used_activation_tokens: std::collections::HashSet<String>,
    /// Escala fracionária para os apps (ver `handlers/fractional_scale.rs`). Só
    /// guardado: o protocolo existe enquanto o estado existir.
    #[allow(dead_code)]
    pub fractional_scale_state: smithay::wayland::fractional_scale::FractionalScaleManagerState,
    pub seat: Seat<Clover>,

    pub config: Config,
    /// Modo atual do gerenciador (float ou tiling).
    pub mode: WmMode,
    pub bindings: Bindings,
    /// Modo de atalhos do i3: o normal ou o `mode resize`.
    pub key_mode: KeyMode,
    /// Teclas cujo "apertar" virou atalho: o "soltar" também não vai para o app.
    pub suppressed_keys: HashSet<u32>,
    /// A tecla Windows foi apertada e nada mais aconteceu (para o "tocar e soltar").
    pub logo_tap: bool,
    /// Ação do "tocar e soltar" a tecla Windows, a rodar depois de entregar a soltura.
    pub logo_tap_action: Option<Action>,

    /// Texto e fontes (carregar as fontes do sistema é caro: uma vez só).
    pub text: clover_draw::text::Text,
    /// As texturas e retângulos das peças desenhadas pela placa (ver `list_render.rs`).
    pub list_cache: crate::list_render::ListCache,
    /// Muda a cada recarga do tema (as barras de título em cache são refeitas).
    pub theme_generation: u64,
    pub pointer_location: Point<f64, Logical>,
    /// Botão da barra de título com o mouse em cima.
    pub hover: Option<(Window, Button)>,
    /// Botão da barra de título apertado (a ação vem ao soltar em cima dele).
    pub pressed: Option<(Window, Button)>,
    /// Botão do mouse cujo clique foi do clover (menu Iniciar, painel aberto...):
    /// nem o apertar nem o soltar vão para o app embaixo.
    pub swallowed_button: Option<u32>,
    /// Último clique numa barra de título (para o duplo clique maximizar).
    pub last_title_click: Option<(Window, Instant)>,
    /// Todas as janelas abertas, de todos os workspaces (na tela ou não).
    pub windows: Vec<Window>,
    /// Próximo número de janela (ver `WinData::id`).
    pub next_window_id: u64,
    /// Janelas minimizadas (fora do `space`), da mais recente para a mais antiga.
    pub minimized: Vec<Window>,
    /// Workspaces que existem (o ativo sempre existe).
    pub workspaces: Vec<Workspace>,
    pub active_workspace: u32,
    /// Modo tiling: último arranjo (para o foco por direção).
    pub arrangement: Arrangement,
    /// Modo tiling: cada janela na tela e o retângulo dela (sem a barra de título).
    pub tile_frames: Vec<(Window, Rect)>,
    /// Modo tiling: barras de título e abas.
    pub tile_titles: Vec<TileTitle>,
    /// Algo mudou na tela: desenhar de novo.
    pub dirty: bool,
    /// A seta pedida pelo app sob o mouse (ou a padrão / escondida).
    pub cursor_status: smithay::input::pointer::CursorImageStatus,
    /// A seta do clover já desenhada.
    pub arrow_cache: Option<crate::cursor::ArrowCache>,
    /// Apps instalados (arquivos `.desktop`), para os ícones e o menu Iniciar.
    pub desktop_entries: Vec<clover_apps::DesktopEntry>,
    /// Ícones dos apps já carregados.
    pub icon_cache: crate::panel::IconCache,
    /// Painel já desenhado, por monitor.
    pub panel_cache: std::collections::HashMap<String, crate::panel::PanelCache>,
    /// Aero Snap: onde a janela arrastada vai encaixar (contorno azul).
    pub snap_preview: Option<Rectangle<i32, Logical>>,
    pub snap_preview_buffers: [smithay::backend::renderer::element::solid::SolidColorBuffer; 4],
    /// A lista do `Alt+Tab` (aberta enquanto o `Alt` está apertado).
    pub switcher: Option<crate::switcher::Switcher>,
    /// Soltou o modificador do `Alt+Tab`: troca depois de entregar a tecla.
    pub switch_commit_pending: bool,
    /// Testes: finge um modificador apertado (ver `debug.rs`, `hold-mod`).
    pub debug_modifier_held: bool,
    /// Papel de parede: imagens abertas e telas montadas.
    pub wallpaper: crate::wallpaper::WallpaperCache,
    /// Rede, Bluetooth, volume e bateria (lidos em segundo plano).
    pub system: clover_system::Status,
    /// O painel aberto a partir do painel (volume, rede, bateria, menus, Central de
    /// Ações...): só um por vez (ver `popups.rs`).
    pub popup: Option<crate::popups::Popup>,
    /// O calendário do relógio (aberto).
    pub calendar: Option<crate::calendar::Calendar>,
    /// A tela de bloqueio (quando bloqueada).
    pub lock: Option<crate::lock::LockScreen>,
    /// Por onde a resposta do PAM volta (ver `lock.rs`).
    pub lock_results: Option<smithay::reexports::calloop::channel::Sender<bool>>,
    /// As notificações dos apps: guardadas e os avisos na tela (ver `notifications.rs`).
    pub notifications: crate::notifications::NotificationsState,
    /// Por onde chegam as leituras do painel de rede (ver `network_flyout.rs`).
    pub network_results:
        Option<smithay::reexports::calloop::channel::Sender<crate::network_flyout::NetworkReport>>,
    /// Modo tela de login (`--greeter`): sem painel, sem menu, sem atalhos; a janela
    /// da tela de login ocupa a tela toda.
    pub greeter: bool,
    /// O processo da tela de login (o clover termina junto com ele).
    pub greeter_pid: Option<u32>,
    /// O menu Iniciar.
    pub start_menu: crate::start_menu::StartMenu,
    /// A bandeja (ícones dos apps no painel e o menu do clique direito).
    pub tray: crate::tray::TrayState,
    /// Janelas minimizadas pelo "mostrar área de trabalho" (voltam no próximo clique).
    pub desktop_hidden: Vec<Window>,
    /// `DISPLAY` dos apps X11 (`:N` do xwayland-satellite), se estiver rodando.
    pub x11_display: Option<String>,
    /// Os `clover-desktop` rodando, um por monitor (D27).
    pub desktop_apps: crate::desktop_icons::DesktopApps,
    /// O `config.lua` foi relido (o backend reaplica o que é dele).
    pub config_reloaded: bool,
    /// `Ctrl+Alt+F1..F12` apertado: o backend troca de console.
    pub vt_request: Option<i32>,
    /// Captura de tela pedida (modo de depuração): salva no próximo quadro.
    pub screenshot_request: Option<std::path::PathBuf>,
    /// O laço de eventos, para ligar timers (repetição de teclas, aviso na tela...).
    pub loop_handle: smithay::reexports::calloop::LoopHandle<'static, CalloopData>,
    /// O aviso na tela das teclas de volume e brilho (ver `osd.rs`).
    pub osd: Option<crate::osd::Osd>,
    /// O relógio que apaga o aviso está ligado.
    pub osd_timer_running: bool,
    /// Uma tecla de volume ou brilho segurada (ver `hardware_keys.rs`).
    pub key_repeat: Option<crate::hardware_keys::KeyRepeat>,
    /// Inatividade: apagar a tela e suspender (ver `idle.rs`).
    pub idle: crate::idle::IdleState,
    /// As superfícies cujos apps pedem a tela acesa.
    pub idle_inhibitors: Vec<WlSurface>,
    /// Os avisos de inatividade pedidos pelos apps (ext-idle-notify).
    pub idle_notifications: Vec<crate::handlers::idle::IdleNotification>,
    /// Pedidos de captura do `wlr-screencopy` esperando o próximo quadro.
    pub screencopy_pending: Vec<crate::handlers::screencopy::PendingCopy>,
    /// As telas fora da tela usadas nas capturas (ver `capture.rs`).
    pub capture: crate::capture::CaptureState,
    /// Print pedido por uma tecla, esperando o fim do quadro (ver `capture.rs`).
    pub screenshot_pending: Option<clover_config::ScreenshotArg>,
    /// A tela escurecida por um instante depois do Win+PrtSc.
    pub flash: Option<crate::frozen::FrozenScreen>,
    /// O recorte de tela aberto (Win+Shift+S, ver `snip.rs`).
    pub snip: Option<crate::snip::Snip>,
}

/// Dados de cada cliente Wayland.
#[derive(Default)]
pub struct ClientState {
    pub compositor_state: CompositorClientState,
}

impl ClientData for ClientState {
    fn initialized(&self, _client_id: ClientId) {}
    fn disconnected(&self, _client_id: ClientId, _reason: DisconnectReason) {}
}

impl Clover {
    pub fn new(
        event_loop: &mut EventLoop<'static, CalloopData>,
        display: Display<Self>,
        config: Config,
    ) -> Self {
        let start_time = Instant::now();
        let dh = display.handle();

        let compositor_state = CompositorState::new::<Self>(&dh);
        let xdg_shell_state = XdgShellState::new::<Self>(&dh);
        let xdg_decoration_state = XdgDecorationState::new::<Self>(&dh);
        let layer_shell_state = WlrLayerShellState::new::<Self>(&dh);
        // Além dos dois formatos obrigatórios, o `Xbgr8888`: é o formato das capturas
        // de tela (os bytes na ordem que a placa devolve, R, G, B; ver `capture.rs`).
        let shm_state = ShmState::new::<Self>(
            &dh,
            vec![smithay::reexports::wayland_server::protocol::wl_shm::Format::Xbgr8888],
        );
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&dh);
        let data_device_state = DataDeviceState::new::<Self>(&dh);
        let viewporter_state = ViewporterState::new::<Self>(&dh);
        let primary_selection_state =
            smithay::wayland::selection::primary_selection::PrimarySelectionState::new::<Self>(&dh);
        // `general.primary_selection = false`: o protocolo some (vale a partir do próximo
        // início; os apps já conectados ficam com o que tinham).
        if !config.general.primary_selection {
            dh.disable_global::<Self>(primary_selection_state.global());
        }
        let idle_inhibit_state = smithay::wayland::idle_inhibit::IdleInhibitManagerState::new::<Self>(&dh);
        let xdg_activation_state = smithay::wayland::xdg_activation::XdgActivationState::new::<Self>(&dh);
        let fractional_scale_state =
            smithay::wayland::fractional_scale::FractionalScaleManagerState::new::<Self>(&dh);
        // ext-idle-notify (versão 2: também o aviso que ignora quem pede a tela acesa).
        dh.create_global::<Self, smithay::reexports::wayland_protocols::ext::idle_notify::v1::server::ext_idle_notifier_v1::ExtIdleNotifierV1, _>(2, ());
        // wlr-screencopy: os apps capturam a tela (D28).
        dh.create_global::<Self, smithay::reexports::wayland_protocols_wlr::screencopy::v1::server::zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1, _>(crate::handlers::screencopy::VERSION, ());
        let mut seat_state = SeatState::new();
        let mut seat: Seat<Self> = seat_state.new_wl_seat(&dh, "seat0");

        let kb = &config.input.keyboard;
        let xkb = XkbConfig {
            rules: "",
            model: &kb.model,
            layout: &kb.layout,
            variant: &kb.variant,
            options: if kb.options.is_empty() {
                None
            } else {
                Some(kb.options.clone())
            },
        };
        if let Err(e) = seat.add_keyboard(xkb, kb.repeat_delay, kb.repeat_rate) {
            tracing::warn!(
                "keyboard layout '{}' failed ({e:?}); using the default",
                kb.layout
            );
            seat.add_keyboard(XkbConfig::default(), kb.repeat_delay, kb.repeat_rate)
                .expect("teclado com o layout padrão do xkb");
        }
        seat.add_pointer();

        let socket_name = Self::init_wayland_listener(display, event_loop);
        let loop_signal = event_loop.get_signal();

        let (bindings, errors) = Bindings::from_config(&config);
        for e in config.errors.iter().chain(errors.iter()) {
            tracing::warn!("config: {e}");
        }
        let mode = config.general.mode;

        Self {
            start_time,
            display_handle: dh,
            loop_signal,
            socket_name,
            space: Space::default(),
            popups: PopupManager::default(),
            compositor_state,
            xdg_shell_state,
            xdg_decoration_state,
            layer_shell_state,
            dmabuf_state: smithay::wayland::dmabuf::DmabufState::new(),
            dmabuf_global: None,
            shm_state,
            output_manager_state,
            seat_state,
            data_device_state,
            viewporter_state,
            idle_inhibit_state,
            primary_selection_state,
            xdg_activation_state,
            used_activation_tokens: Default::default(),
            fractional_scale_state,
            seat,
            config,
            mode,
            bindings,
            key_mode: KeyMode::Default,
            suppressed_keys: HashSet::new(),
            logo_tap: false,
            logo_tap_action: None,
            text: clover_draw::text::Text::new(),
            list_cache: crate::list_render::ListCache::default(),
            theme_generation: 0,
            pointer_location: Point::from((0.0, 0.0)),
            hover: None,
            pressed: None,
            swallowed_button: None,
            last_title_click: None,
            windows: Vec::new(),
            next_window_id: 1,
            minimized: Vec::new(),
            workspaces: Vec::new(),
            active_workspace: 1,
            arrangement: Arrangement::default(),
            tile_frames: Vec::new(),
            tile_titles: Vec::new(),
            dirty: true,
            cursor_status: smithay::input::pointer::CursorImageStatus::default_named(),
            arrow_cache: None,
            vt_request: None,
            config_reloaded: false,
            x11_display: None,
            desktop_apps: Default::default(),
            desktop_entries: clover_apps::desktop_entries(&clover_apps::data_dirs()),
            icon_cache: Default::default(),
            panel_cache: Default::default(),
            desktop_hidden: Vec::new(),
            start_menu: Default::default(),
            tray: Default::default(),
            lock: None,
            lock_results: None,
            network_results: None,
            notifications: Default::default(),
            greeter: false,
            greeter_pid: None,
            calendar: None,
            system: Default::default(),
            popup: None,
            wallpaper: Default::default(),
            switcher: None,
            switch_commit_pending: false,
            debug_modifier_held: false,
            snap_preview: None,
            snap_preview_buffers: Default::default(),
            screenshot_request: None,
            loop_handle: event_loop.handle(),
            osd: None,
            osd_timer_running: false,
            key_repeat: None,
            idle: crate::idle::IdleState::new(),
            idle_inhibitors: Vec::new(),
            idle_notifications: Vec::new(),
            screencopy_pending: Vec::new(),
            capture: Default::default(),
            screenshot_pending: None,
            flash: None,
            snip: None,
        }
    }

    /// Abre o socket Wayland (`wayland-N`) e liga o display ao laço de eventos.
    fn init_wayland_listener(display: Display<Self>, event_loop: &mut EventLoop<CalloopData>) -> OsString {
        let listening_socket = ListeningSocketSource::new_auto().expect("socket Wayland");
        let socket_name = listening_socket.socket_name().to_os_string();
        let handle = event_loop.handle();

        handle
            .insert_source(listening_socket, move |client_stream, _, data| {
                if let Err(e) = data
                    .state
                    .display_handle
                    .insert_client(client_stream, Arc::new(ClientState::default()))
                {
                    tracing::warn!("new client rejected: {e}");
                }
            })
            .expect("socket no laço de eventos");

        handle
            .insert_source(
                Generic::new(display, Interest::READ, Mode::Level),
                |_, display, data| {
                    // Seguro: o display não é derrubado enquanto a fonte existe.
                    unsafe {
                        display.get_mut().dispatch_clients(&mut data.state).ok();
                    }
                    Ok(PostAction::Continue)
                },
            )
            .expect("display no laço de eventos");

        socket_name
    }

    /// Área útil do monitor em que está o ponto: o monitor sem o painel (e sem as
    /// bordas reservadas por barras de terceiros).
    pub fn work_area_at(&self, p: Point<f64, Logical>) -> Rectangle<i32, Logical> {
        let output = self
            .space
            .output_under(p)
            .next()
            .or_else(|| self.space.outputs().next())
            .cloned();
        let Some(output) = output else {
            return Rectangle::from_size((1280, 800).into());
        };
        let Some(area) = self.space.output_geometry(&output) else {
            return Rectangle::from_size((1280, 800).into());
        };
        let without_panel = match self.panel_rect(area) {
            None => area,
            // Painel em cima: a área começa abaixo dele.
            Some(panel) if panel.loc.y == area.loc.y => Rectangle::new(
                (area.loc.x, area.loc.y + panel.size.h).into(),
                (area.size.w, area.size.h - panel.size.h).into(),
            ),
            Some(panel) => Rectangle::new(area.loc, (area.size.w, area.size.h - panel.size.h).into()),
        };
        // Barras de terceiros (layer-shell) também reservam a borda delas.
        self.without_layer_zones(&output, without_panel)
    }

    /// A janela (na tela) cuja superfície principal é `surface`.
    pub fn window_for_surface(&self, surface: &WlSurface) -> Option<Window> {
        for w in self.space.elements() {
            if let Some(toplevel) = w.toplevel()
                && toplevel.wl_surface() == surface
            {
                return Some(w.clone());
            }
        }
        None
    }

    /// A janela usa a moldura do Windows 10 (modo float, ou flutuando no tiling).
    pub fn uses_float_frame(&self, w: &Window) -> bool {
        self.mode == WmMode::Float || crate::window_data::with_data(w, |d| d.floating)
    }

    /// Janela em foco no teclado.
    pub fn focused_window(&self) -> Option<Window> {
        let focus = self.seat.get_keyboard()?.current_focus()?;
        self.window_for_surface(&focus)
    }

    /// Aplica o teclado do `config.lua` (layout e repetição).
    pub fn apply_keyboard_config(&mut self) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let kb = self.config.input.keyboard.clone();
        let options = if kb.options.is_empty() {
            None
        } else {
            Some(kb.options.clone())
        };
        let xkb = XkbConfig {
            rules: "",
            model: &kb.model,
            layout: &kb.layout,
            variant: &kb.variant,
            options,
        };
        if let Err(e) = keyboard.set_xkb_config(self, xkb) {
            tracing::warn!("keyboard layout '{}' failed: {e:?}", kb.layout);
        }
        keyboard.change_repeat_info(kb.repeat_rate, kb.repeat_delay);
    }

    /// Dá o foco do teclado a uma janela e a põe na frente (ou tira o foco de todas).
    pub fn focus_window(&mut self, window: Option<&Window>) {
        let serial = SERIAL_COUNTER.next_serial();
        // No tiling, a árvore também precisa saber (abas mudam de janela visível).
        if let Some(w) = window
            && self.mode == WmMode::Tiling
        {
            let id = crate::window_data::with_data(w, |d| d.id);
            if self.active_tree().focused_window() != Some(id) {
                self.active_tree().focus_window(id);
                self.arrange();
            }
        }
        // Só vai para a frente quem tem a moldura do Windows (no tiling, uma janela lado
        // a lado na frente cobriria as flutuantes).
        if let Some(w) = window
            && self.uses_float_frame(w)
        {
            self.space.raise_element(w, true);
        }
        // Ativa (cores de "em foco") só a janela escolhida.
        for other in self.space.elements() {
            other.set_activated(Some(other) == window);
        }
        let surface = window.and_then(|w| w.toplevel()).map(|t| t.wl_surface().clone());
        if let Some(kb) = self.seat.get_keyboard() {
            kb.set_focus(self, surface, serial);
        }
        for w in self.space.elements() {
            if let Some(t) = w.toplevel() {
                t.send_pending_configure();
            }
        }
        self.dirty = true;
    }

    /// Foco para a janela de cima (depois de fechar/minimizar a que tinha o foco).
    pub fn focus_topmost(&mut self) {
        let top = self.space.elements().next_back().cloned();
        self.focus_window(top.as_ref());
    }

    /// Roda um comando pelo `sh` (com `$terminal` e `$file_manager` trocados).
    pub fn spawn(&mut self, cmd: &str) {
        self.spawn_child(cmd);
    }

    /// Como `spawn`, devolvendo o número do processo (para saber quando ele termina).
    pub fn spawn_child(&mut self, cmd: &str) -> Option<u32> {
        let cmd = cmd
            .replace(
                "$terminal",
                &clover_config::resolve_terminal(&self.config.general.terminal),
            )
            .replace("$file_manager", &self.config.general.file_manager);
        tracing::info!("exec: {cmd}");
        let mut c = std::process::Command::new("/bin/sh");
        c.arg("-c").arg(&cmd).env("WAYLAND_DISPLAY", &self.socket_name);
        // Para os apps saberem em que desktop estão (portais, temas, menus).
        c.env("XDG_CURRENT_DESKTOP", "clover")
            .env("XDG_SESSION_TYPE", "wayland");
        // Um código de ativação: o programa pode trazer a própria janela (ou, se for de
        // instância única, a do processo que já estava aberto) para a frente.
        c.env("XDG_ACTIVATION_TOKEN", self.new_activation_token());
        // Apps X11: o display do xwayland-satellite (nunca o X do desktop por baixo).
        match &self.x11_display {
            Some(display) => c.env("DISPLAY", display),
            None => c.env_remove("DISPLAY"),
        };
        match c.spawn() {
            Ok(child) => Some(child.id()),
            Err(e) => {
                tracing::warn!("exec '{cmd}' failed: {e}");
                None
            }
        }
    }
}
