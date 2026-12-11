//! Teclado e mouse: atalhos, foco, cliques na barra de título e nas bordas.
//!
//! Os eventos chegam do backend (`InputEvent`) e saem para o app em foco pelo
//! `Seat` (o conjunto teclado + mouse do Smithay), a não ser que o clover os use.

use std::time::{Duration, Instant};

use clover_config::{Action, Mods, WmMode};
use clover_draw::deco::Button;
use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, KeyState,
        KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
    },
    desktop::{Window, WindowSurfaceType},
    input::{
        keyboard::{FilterResult, Keysym, KeysymHandle, ModifiersState},
        pointer::{AxisFrame, ButtonEvent, GrabStartData, MotionEvent},
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, SERIAL_COUNTER, Serial},
};

use crate::bindings::{has_mods, mods_of};
use crate::decorations::{Hit, ResizeEdge};
use crate::handlers::layer_shell;
use crate::outputs::clamp_to_outputs;
use crate::state::Clover;
use crate::window_data::surface_origin;

/// Botões do mouse (códigos do kernel Linux, `linux/input-event-codes.h`).
pub const BTN_LEFT: u32 = 0x110;
pub const BTN_RIGHT: u32 = 0x111;
pub const BTN_MIDDLE: u32 = 0x112;

/// Dois cliques na barra dentro deste tempo = duplo clique (maximiza/restaura).
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// Uma rolagem, já lida do backend (o comando `scroll` dos testes monta uma igual).
#[derive(Clone, Copy)]
pub struct Scroll {
    pub horizontal: AxisAmount,
    pub vertical: AxisAmount,
    pub source: AxisSource,
    pub time: u32,
}

/// Quanto rolou num eixo: a distância (touchpad e a maioria das rodinhas) e/ou os
/// "cliques" da rodinha (120 por clique).
#[derive(Clone, Copy, Default)]
pub struct AxisAmount {
    pub amount: Option<f64>,
    pub clicks_v120: Option<f64>,
}

impl AxisAmount {
    /// A distância rolada; sem ela, cada clique da rodinha vale 15 (o mesmo que o
    /// libinput dá a uma rodinha comum).
    pub fn distance(&self) -> f64 {
        self.amount
            .unwrap_or_else(|| self.clicks_v120.unwrap_or(0.0) * 15.0 / 120.0)
    }
}

/// Arrasto a começar depois de um clique.
enum GrabRequest {
    Move(Window),
    Resize(Window, ResizeEdge),
}

/// O xkb transforma `Ctrl+Alt+F1..F12` nas teclas "trocar para o console 1..12".
fn console_number(sym: Keysym) -> Option<i32> {
    let first = Keysym::XF86_Switch_VT_1.raw();
    let last = Keysym::XF86_Switch_VT_12.raw();
    let raw = sym.raw();
    if (first..=last).contains(&raw) {
        Some((raw - first + 1) as i32)
    } else {
        None
    }
}

/// Uma das teclas modificadoras (Alt, Ctrl, Super).
fn is_modifier_key(syms: &[Keysym]) -> bool {
    let modifiers = [
        Keysym::Alt_L,
        Keysym::Alt_R,
        Keysym::Control_L,
        Keysym::Control_R,
        Keysym::Super_L,
        Keysym::Super_R,
        Keysym::ISO_Level3_Shift,
    ];
    syms.iter().any(|s| modifiers.contains(s))
}

fn is_logo_key(syms: &[Keysym]) -> bool {
    syms.contains(&Keysym::Super_L) || syms.contains(&Keysym::Super_R)
}

impl Clover {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event } => self.on_key::<I>(event),
            InputEvent::PointerMotion { event } => {
                // Mouse e touchpad mandam quanto andaram (não onde estão).
                let delta: Point<f64, Logical> = (event.delta_x(), event.delta_y()).into();
                let moved = self.pointer_location + delta;
                let screens: Vec<_> = self
                    .space
                    .outputs()
                    .filter_map(|o| self.space.output_geometry(o))
                    .collect();
                let pos = clamp_to_outputs(moved, &screens);
                self.pointer_moved(pos, event.time_msec());
            }
            InputEvent::PointerMotionAbsolute { event } => {
                let Some(output) = self.space.outputs().next().cloned() else {
                    return;
                };
                let Some(geo) = self.space.output_geometry(&output) else {
                    return;
                };
                let pos = event.position_transformed(geo.size) + geo.loc.to_f64();
                self.pointer_moved(pos, event.time_msec());
            }
            InputEvent::PointerButton { event } => {
                self.pointer_button(event.button_code(), event.state(), event.time_msec());
            }
            InputEvent::PointerAxis { event } => self.on_axis::<I>(event),
            _ => {}
        }
    }

    // ---------------------------------------------------------------------
    // Teclado
    // ---------------------------------------------------------------------

    fn on_key<I: InputBackend>(&mut self, event: I::KeyboardKeyEvent) {
        let time = Event::time_msec(&event);
        self.handle_key(event.key_code(), event.state(), time);
    }

    /// Uma tecla apertada ou solta, pelo caminho inteiro (atalhos, tela bloqueada,
    /// menus, app em foco). Os comandos de teste `press`/`hold` também passam aqui.
    pub fn handle_key(&mut self, code: smithay::input::keyboard::Keycode, state: KeyState, time: u32) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        self.idle_activity();
        // Tela apagada: a tecla só acende os monitores (nem atalho nem app recebem;
        // a soltura dela também é engolida).
        if self.idle.screen_off && state == KeyState::Pressed {
            self.set_screen_off(false);
            self.suppressed_keys.insert(code.raw());
            return;
        }
        let serial = SERIAL_COUNTER.next_serial();
        // O filtro decide: a tecla vira atalho (Intercept) ou vai para o app (Forward).
        let action = keyboard.input::<Action, _>(self, code, state, serial, time, |clover, mods, handle| {
            clover.filter_key(code.raw(), state, mods, &handle)
        });
        if let Some(action) = action {
            self.run(action);
        }
        // A tecla Windows tocada sozinha: a soltura foi para o app (para ele saber que
        // ela foi solta) e a ação roda agora.
        if let Some(action) = self.logo_tap_action.take() {
            self.run(action);
        }
        // Soltou o Alt do Alt+Tab: troca de janela agora (fora do filtro do teclado).
        if std::mem::take(&mut self.switch_commit_pending) {
            self.finish_switch();
        }
    }

    fn filter_key(
        &mut self,
        code: u32,
        state: KeyState,
        mods: &ModifiersState,
        handle: &KeysymHandle<'_>,
    ) -> FilterResult<Action> {
        let syms = handle.raw_syms();
        let syms = syms.as_slice();
        match state {
            KeyState::Pressed => {
                // Ctrl+Alt+F1..F12: trocar de console (na sessão de verdade).
                if let Some(vt) = console_number(handle.modified_sym()) {
                    self.vt_request = Some(vt);
                    self.suppressed_keys.insert(code);
                    return FilterResult::Intercept(Action::Nop);
                }
                if is_logo_key(syms) {
                    // Pode ser o começo de um "tocar e soltar" (menu Iniciar).
                    self.logo_tap = true;
                    return FilterResult::Forward;
                }
                self.logo_tap = false;
                // Teclas de som, mídia e brilho: valem sempre (também com a tela
                // bloqueada, na tela de login e com menus abertos), como no Windows 10.
                if let Some(action) = self.hardware_key_action(mods, syms) {
                    self.suppressed_keys.insert(code);
                    self.start_key_repeat(code, &action);
                    return FilterResult::Intercept(action);
                }
                // Tela bloqueada: as teclas são do campo da senha (nada vai para os apps).
                if self.is_locked() {
                    let character = handle.modified_sym().key_char();
                    self.lock_key(handle.modified_sym(), character);
                    self.suppressed_keys.insert(code);
                    return FilterResult::Intercept(Action::Nop);
                }
                // Recorte de tela aberto: as teclas são dele (Esc cancela).
                if self.snip.is_some() {
                    self.snip_key(syms.contains(&Keysym::Escape));
                    self.suppressed_keys.insert(code);
                    return FilterResult::Intercept(Action::Nop);
                }
                // Tela de login: nenhum atalho (as teclas vão para a tela de login).
                if self.greeter {
                    return FilterResult::Forward;
                }
                // Alt+Tab aberto: Esc cancela.
                if self.switcher.is_some() && syms.contains(&Keysym::Escape) {
                    self.cancel_switch();
                    self.suppressed_keys.insert(code);
                    return FilterResult::Intercept(Action::Nop);
                }
                // Painel aberto (rede, volume, calendário...): Esc fecha; o painel de
                // rede usa as teclas para a senha.
                if self.popup.is_some() || self.calendar.is_some() {
                    let character = handle.modified_sym().key_char();
                    let typing = !mods.ctrl && !mods.alt && !mods.logo;
                    if self.popup_key(handle.modified_sym(), character.filter(|_| typing)) {
                        self.suppressed_keys.insert(code);
                        return FilterResult::Intercept(Action::Nop);
                    }
                }
                // Menu da bandeja aberto: Esc fecha.
                if self.tray.menu.is_some() && syms.contains(&Keysym::Escape) {
                    self.close_tray_menu();
                    self.suppressed_keys.insert(code);
                    return FilterResult::Intercept(Action::Nop);
                }
                // Menu Iniciar aberto: as teclas são dele (digitar busca).
                if self.start_menu.open {
                    let character = handle.modified_sym().key_char();
                    let typing = !mods.ctrl && !mods.alt && !mods.logo;
                    self.start_menu_key(handle.modified_sym(), character.filter(|_| typing));
                    self.suppressed_keys.insert(code);
                    return FilterResult::Intercept(Action::Nop);
                }
                let action = self.bindings.find(self.mode, self.key_mode, mods_of(mods), syms);
                match action {
                    Some(action) => {
                        // O "soltar" desta tecla também não vai para o app.
                        self.suppressed_keys.insert(code);
                        FilterResult::Intercept(action)
                    }
                    None => FilterResult::Forward,
                }
            }
            KeyState::Released => {
                // Soltou a tecla de volume/brilho segurada: para de repetir.
                if self.key_repeat.as_ref().is_some_and(|r| r.code == code) {
                    self.stop_key_repeat();
                }
                if self.suppressed_keys.remove(&code) {
                    return FilterResult::Intercept(Action::Nop);
                }
                // Alt+Tab aberto e soltou o modificador: troca (a soltura vai para o app).
                if self.switcher.is_some() && is_modifier_key(syms) {
                    self.switch_commit_pending = true;
                }
                // Com a tela bloqueada, tocar o Super não abre nada (o menu Iniciar
                // ficaria aberto escondido atrás do bloqueio).
                let tapped = is_logo_key(syms)
                    && std::mem::take(&mut self.logo_tap)
                    && !self.greeter
                    && !self.is_locked();
                if tapped {
                    let only_logo = Mods {
                        logo: true,
                        ..Mods::default()
                    };
                    self.logo_tap_action = self.bindings.find(self.mode, self.key_mode, only_logo, &[]);
                }
                FilterResult::Forward
            }
        }
    }

    /// Solta todas as teclas que o clover acha que estão apertadas. Usado quando a
    /// janela do `--winit` perde o foco: o "soltou" de uma tecla (Super, Alt...) vai
    /// para o desktop por baixo, e sem isto o clover acharia que ela continua
    /// apertada. Com o Super "preso", todo clique numa janela vira "Mod+arrastar"
    /// (mover): os apps não recebem cliques e o X não fecha.
    pub fn release_all_keys(&mut self) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let time = self.start_time.elapsed().as_millis() as u32;
        for keycode in keyboard.pressed_keys() {
            // O filtro só repassa: soltar aqui não pode disparar atalho (nem o
            // "Super sozinho abre o menu Iniciar").
            keyboard.input::<(), _>(
                self,
                keycode,
                KeyState::Released,
                SERIAL_COUNTER.next_serial(),
                time,
                |_, _, _| FilterResult::Forward,
            );
        }
        self.logo_tap = false;
        self.logo_tap_action = None;
        self.stop_key_repeat();
    }

    /// A ação de uma tecla de som, mídia ou brilho (as que valem até com a tela
    /// bloqueada), se a tecla apertada for uma delas.
    fn hardware_key_action(&self, mods: &ModifiersState, syms: &[Keysym]) -> Option<Action> {
        let action = self
            .bindings
            .find(self.mode, self.key_mode, mods_of(mods), syms)?;
        if action.works_when_locked() {
            Some(action)
        } else {
            None
        }
    }

    // ---------------------------------------------------------------------
    // Mouse
    // ---------------------------------------------------------------------

    /// Superfície do app sob o mouse (sem contar as molduras do clover) e a posição da
    /// superfície na tela.
    pub fn surface_under(&self, p: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        // Tela bloqueada: o mouse não chega a nenhum app.
        let over_clover =
            self.over_start_menu(p) || self.over_calendar(p) || self.over_popup(p) || self.over_toast(p);
        if self.is_locked() || over_clover {
            return None;
        }
        // Na ordem do desenho: Overlay, painel, Top, janelas, Bottom e Background.
        if let Some(found) = self.layer_surface_under(p, &layer_shell::OVER_PANEL) {
            return Some(found);
        }
        if self.over_panel(p) {
            return None;
        }
        if let Some(found) = self.layer_surface_under(p, &layer_shell::UNDER_PANEL) {
            return Some(found);
        }
        let Some((window, hit)) = self.frame_at(p) else {
            return self.layer_surface_under(p, &layer_shell::BEHIND_WINDOWS);
        };
        if hit != Hit::Content {
            return None;
        }
        let loc = self.space.element_location(&window)?;
        let origin = surface_origin(&window, loc);
        let (surface, offset) = window.surface_under(p - origin.to_f64(), WindowSurfaceType::ALL)?;
        Some((surface, (offset + origin).to_f64()))
    }

    pub fn pointer_moved(&mut self, pos: Point<f64, Logical>, time: u32) {
        self.idle_activity();
        // Tela apagada: mexer o mouse só acende os monitores; a seta fica onde estava
        // (nada de passar por cima de botões no escuro).
        if self.idle.screen_off {
            self.set_screen_off(false);
            return;
        }
        self.pointer_location = pos;
        // Na sessão de verdade quem desenha a seta é o clover (num quadro novo): sem isto
        // ela só andaria quando outra coisa pedisse desenho, aos saltos. A seta vai no
        // plano de cursor da placa, então o quadro sai barato.
        self.dirty = true;
        // Recorte de tela aberto: o mouse é dele (os apps não veem nada).
        if self.snip.is_some() {
            self.snip_motion(pos);
            return;
        }
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        // O painel aberto (volume...) recebe o movimento mesmo com o botão apertado: o
        // Smithay considera o mouse "preso" enquanto o botão está apertado, e sem isto o
        // arrasto do controle de volume não andava. (Com um painel aberto não há janela
        // sendo movida: o clique fora dele só fecha o painel.)
        if !self.is_locked() {
            self.popup_motion(pos);
        }
        // Botão da barra de título apertado: o "mouse em cima" segue o mouse, para
        // soltar fora do botão cancelar (como no Windows), mesmo com o mouse "preso".
        if self.pressed.is_some() {
            self.update_hover(pos);
        }
        if !pointer.is_grabbed() && !self.is_locked() {
            self.start_menu_motion(pos);
            self.tray_menu_motion(pos);
            self.calendar_motion(pos);
            self.toasts_motion(pos);
            self.update_hover(pos);
            self.focus_follows_mouse(pos);
        }
        let under = self.surface_under(pos);
        let serial = SERIAL_COUNTER.next_serial();
        pointer.motion(
            self,
            under,
            &MotionEvent {
                location: pos,
                serial,
                time,
            },
        );
        pointer.frame(self);
    }

    /// O foco vai para a janela sob o mouse (padrão do i3; configurável nos dois modos).
    fn focus_follows_mouse(&mut self, pos: Point<f64, Logical>) {
        // Em cima de algo do clover (menu Iniciar, painel aberto, aviso...) a janela
        // embaixo não ganha o foco; nem um lançador que pediu o teclado só para si o perde.
        let over_clover = self.over_panel(pos)
            || self.over_start_menu(pos)
            || self.over_calendar(pos)
            || self.over_popup(pos)
            || self.over_toast(pos);
        if over_clover || self.exclusive_layer_has_keyboard() {
            return;
        }
        let enabled = match self.mode {
            WmMode::Float => self.config.float.focus_follows_mouse,
            WmMode::Tiling => self.config.tiling.focus_follows_mouse,
        };
        if !enabled {
            return;
        }
        let Some((window, Hit::Content)) = self.frame_at(pos) else {
            return;
        };
        if self.focused_window().as_ref() != Some(&window) {
            self.focus_window(Some(&window));
        }
    }

    /// Qual botão da barra de título está com o mouse em cima.
    fn update_hover(&mut self, pos: Point<f64, Logical>) {
        let covered = self.over_panel(pos)
            || self.over_start_menu(pos)
            || self.over_calendar(pos)
            || self.over_popup(pos)
            || self.over_toast(pos);
        let hover = match self.frame_at(pos).filter(|_| !covered) {
            Some((w, Hit::Button(b))) => Some((w, b)),
            _ => None,
        };
        if hover != self.hover {
            self.hover = hover;
            self.dirty = true;
        }
    }

    pub fn pointer_button(&mut self, button: u32, state: ButtonState, time: u32) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let serial = SERIAL_COUNTER.next_serial();
        self.logo_tap = false;
        self.idle_activity();
        // Tela apagada: o clique só acende os monitores (o apertar e o soltar não
        // chegam a nenhum app nem a botão nenhum).
        if self.idle.screen_off && state == ButtonState::Pressed {
            self.set_screen_off(false);
            self.swallowed_button = Some(button);
            return;
        }
        // Recorte de tela aberto: os cliques são dele.
        if self.snip.is_some() {
            self.snip_button(button, state);
            return;
        }

        // Com algo do clover aberto (menu Iniciar, painel de volume, calendário...), o
        // clique é dele: dentro, usa; fora, só fecha. O app embaixo não recebe nem o
        // apertar nem o soltar (antes recebia, e um clique fora do menu também clicava
        // na janela ou abria o menu da área de trabalho).
        let clover_owns_click = state == ButtonState::Pressed && self.anything_open() && !self.is_locked();
        if state == ButtonState::Pressed
            && !pointer.is_grabbed()
            && let Some(request) = self.press(button)
        {
            // O arrasto começa antes de entregar o clique: assim o app embaixo não
            // recebe esse clique (com `Mod`+arrastar o mouse está sobre ele).
            self.start_grab(request, button, serial);
        }
        if state == ButtonState::Released && button == BTN_LEFT {
            self.release_titlebar_button();
            self.popup_release();
        }
        if clover_owns_click {
            self.swallowed_button = Some(button);
            return;
        }
        if state == ButtonState::Released && self.swallowed_button == Some(button) {
            self.swallowed_button = None;
            return;
        }

        pointer.button(
            self,
            &ButtonEvent {
                button,
                state,
                serial,
                time,
            },
        );
        pointer.frame(self);
    }

    /// Clique apertado: foco, botões da barra, e se é para começar um arrasto.
    fn press(&mut self, button: u32) -> Option<GrabRequest> {
        let pos = self.pointer_location;
        // Tela bloqueada: cliques não fazem nada.
        if self.is_locked() {
            return None;
        }
        // Algo aberto a partir do painel e clique no painel: fecha tudo. Se o clique
        // foi no item que abriu o que estava aberto, só fecha (é o "clicar de novo");
        // se foi em outro, esse outro faz o seu papel (abre o seu painel).
        if self.over_panel(pos) && self.anything_open() {
            let slot = self.panel_at(pos);
            let same = slot.is_some() && slot == self.open_opener();
            self.close_popups();
            if same {
                return None;
            }
        }
        // Aviso de notificação (fica por cima das janelas, sem nada aberto).
        if !self.anything_open() && self.over_toast(pos) {
            self.toasts_press(pos, button);
            return None;
        }
        // Menu da bandeja aberto: clique numa linha dele, ou fora (fecha).
        if self.tray.menu.is_some() {
            self.tray_menu_press(pos);
            return None;
        }
        // Menu aberto: clique nele, ou fora (fecha). O botão Iniciar fecha também.
        if self.start_menu.open
            && !(self.over_panel(pos) && self.panel_at(pos) == Some(crate::panel::Slot::Start))
        {
            if button == BTN_LEFT || !self.over_start_menu(pos) {
                self.start_menu_click(pos);
            }
            return None;
        }
        // Painel aberto (volume, rede...): clique nele ou fora (fecha).
        if self.popup.is_some() {
            self.popup_press(pos, button);
            return None;
        }
        // Calendário aberto: clique nele (setas) ou fora (fecha).
        if self.calendar.is_some() {
            self.calendar_click(pos);
            return None;
        }
        // Superfícies de camada (barras, lançadores): o clique é delas.
        if self.layer_press(pos, &layer_shell::OVER_PANEL) {
            return None;
        }
        if self.over_panel(pos) {
            match self.panel_at(pos) {
                // A bandeja usa os três botões (ativar, menu, ação secundária).
                Some(crate::panel::Slot::Tray(i)) => self.tray_clicked(i, button),
                Some(slot) if button == BTN_LEFT => self.panel_clicked(slot),
                // Clique direito nos ícones de sistema: o menu de cada um.
                Some(slot) if button == BTN_RIGHT => self.open_system_menu(slot),
                _ => {}
            }
            return None;
        }
        if self.layer_press(pos, &layer_shell::UNDER_PANEL) {
            return None;
        }
        let Some((window, hit)) = self.frame_at(pos) else {
            if self.layer_press(pos, &layer_shell::BEHIND_WINDOWS) {
                return None;
            }
            // Clique na área de trabalho: nenhuma janela ativa (como no Windows).
            self.focus_window(None);
            return None;
        };
        self.focus_window(Some(&window));

        // Lado a lado (tiling): clicar só dá o foco (barras e bordas não arrastam).
        if !self.uses_float_frame(&window) {
            return None;
        }

        // Mod + arrastar: move (esquerdo) ou redimensiona (direito), como no i3.
        let pressed = self
            .seat
            .get_keyboard()
            .map(|k| k.modifier_state())
            .unwrap_or_default();
        if has_mods(mods_of(&pressed), self.bindings.main_mod) {
            if button == BTN_LEFT {
                return Some(GrabRequest::Move(window));
            }
            if button == BTN_RIGHT {
                let edges = self.nearest_corner(&window, pos);
                return Some(GrabRequest::Resize(window, edges));
            }
        }
        if button != BTN_LEFT {
            return None;
        }
        match hit {
            Hit::Content => None,
            Hit::Button(b) => {
                self.pressed = Some((window, b));
                self.dirty = true;
                None
            }
            Hit::Title => self.click_title(window),
            Hit::Edge(edges) => Some(GrabRequest::Resize(window, edges)),
        }
    }

    /// Clique na barra de título: duplo clique maximiza/restaura; senão, arrasta.
    fn click_title(&mut self, window: Window) -> Option<GrabRequest> {
        let now = Instant::now();
        let is_double = match self.last_title_click.take() {
            Some((last_window, when)) => last_window == window && now - when < DOUBLE_CLICK,
            None => false,
        };
        if is_double {
            self.toggle_maximize(&window);
            return None;
        }
        self.last_title_click = Some((window.clone(), now));
        Some(GrabRequest::Move(window))
    }

    /// Soltou o botão esquerdo: se apertou um botão da barra e soltou em cima dele,
    /// faz a ação (como em qualquer botão do Windows).
    fn release_titlebar_button(&mut self) {
        let Some((window, button)) = self.pressed.take() else {
            return;
        };
        self.dirty = true;
        let still_over = self.hover.as_ref() == Some(&(window.clone(), button));
        if !still_over {
            return;
        }
        match button {
            Button::Close => self.close(&window),
            Button::Maximize => self.toggle_maximize(&window),
            Button::Minimize => self.minimize(&window),
        }
    }

    fn start_grab(&mut self, request: GrabRequest, button: u32, serial: Serial) {
        let start = GrabStartData {
            focus: None,
            button,
            location: self.pointer_location,
        };
        match request {
            GrabRequest::Move(w) => self.start_move(w, start, serial),
            GrabRequest::Resize(w, edges) => self.start_resize(w, start, edges, serial),
        }
    }

    /// `Mod` + botão direito: puxa o canto mais perto do mouse (como no i3).
    fn nearest_corner(&self, w: &Window, p: Point<f64, Logical>) -> ResizeEdge {
        let Some(loc) = self.space.element_location(w) else {
            return ResizeEdge::BOTTOM_RIGHT;
        };
        let size = w.geometry().size;
        let center_x = loc.x as f64 + size.w as f64 / 2.0;
        let center_y = loc.y as f64 + size.h as f64 / 2.0;
        let horizontal = if p.x < center_x {
            ResizeEdge::LEFT
        } else {
            ResizeEdge::RIGHT
        };
        let vertical = if p.y < center_y {
            ResizeEdge::TOP
        } else {
            ResizeEdge::BOTTOM
        };
        horizontal | vertical
    }

    /// Rodinha do mouse e rolagem do touchpad: lê o evento do backend e segue em
    /// `scroll`.
    fn on_axis<I: InputBackend>(&mut self, event: I::PointerAxisEvent) {
        let read = |axis: Axis| AxisAmount {
            amount: event.amount(axis),
            clicks_v120: event.amount_v120(axis),
        };
        let scroll = Scroll {
            horizontal: read(Axis::Horizontal),
            vertical: read(Axis::Vertical),
            source: event.source(),
            time: event.time_msec(),
        };
        self.scroll(scroll);
    }

    /// Uma rolagem: no ícone do volume ou num painel aberto, quem usa é o clover; senão
    /// vai para o app sob o mouse. (Os testes chamam direto, pelo comando `scroll`.)
    pub fn scroll(&mut self, scroll: Scroll) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        self.idle_activity();
        if self.idle.screen_off {
            self.set_screen_off(false);
            return;
        }
        // Quanto rolou na vertical; rodinhas que só mandam "cliques" valem 15 por clique.
        let vertical = scroll.vertical.distance();
        // Rodinha no ícone do volume ou no controle: sobe/desce o volume.
        let on_volume_icon = self.over_panel(self.pointer_location)
            && self.panel_at(self.pointer_location) == Some(crate::panel::Slot::Volume);
        if on_volume_icon {
            if vertical != 0.0 {
                self.volume_scroll(vertical);
            }
            return;
        }
        // Rodinha em cima de um painel aberto (volume, lista da Central de Ações).
        if self.over_popup(self.pointer_location) {
            if vertical != 0.0 {
                self.popup_scroll(vertical);
            }
            return;
        }
        // Rodinha em cima do menu Iniciar: rola a lista de apps.
        if self.over_start_menu(self.pointer_location) {
            self.start_menu_scroll(vertical);
            return;
        }
        let source = scroll.source;
        let mut frame = AxisFrame::new(scroll.time).source(source);
        for (axis, value) in [
            (Axis::Horizontal, scroll.horizontal),
            (Axis::Vertical, scroll.vertical),
        ] {
            let amount = value.distance();
            if amount != 0.0 {
                frame = frame.value(axis, amount);
                if let Some(v120) = value.clicks_v120 {
                    frame = frame.v120(axis, v120 as i32);
                }
            } else if source == AxisSource::Finger && value.amount == Some(0.0) {
                // Dedos saíram do touchpad: a rolagem "com inércia" pode parar.
                frame = frame.stop(axis);
            }
        }
        pointer.axis(self, frame);
        pointer.frame(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn consoles() {
        assert_eq!(console_number(Keysym::XF86_Switch_VT_1), Some(1));
        assert_eq!(console_number(Keysym::XF86_Switch_VT_12), Some(12));
        assert_eq!(console_number(Keysym::F1), None);
    }
}
