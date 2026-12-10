//! Modo de depuração (`CLOVER_DEBUG_CTL=1`): o clover lê comandos de
//! `$XDG_RUNTIME_DIR/clover-ctl-<socket>` para testes automáticos.
//!
//! Comandos (um por linha):
//! - `shot CAMINHO.png`: captura a tela do clover no próximo quadro;
//! - `move X Y`: põe o mouse em (X, Y);
//! - `down` / `up`: aperta/solta o botão esquerdo;
//! - `click`: aperta e solta;
//! - `action TEXTO`: roda uma ação de atalho (`maximize toggle`, `kill`...);
//! - `exec COMANDO`: abre um programa;
//! - `type TEXTO` / `key NOME`: digita na tela bloqueada, no painel aberto (a senha do
//!   painel de rede) ou no menu Iniciar aberto
//!   (ex.: `key Return`);
//! - `hold-mod` / `release-mod`: finge segurar e soltar o Alt (para o `Alt+Tab`);
//! - `send-key NOME` / `send-text TEXTO`: aperta teclas de verdade no app em foco
//!   (pelo teclado do clover, sem passar pelos atalhos). Ex.: `send-key Return`;
//! - `scroll DISTÂNCIA`: rodinha do mouse (15 = um clique para baixo; negativo sobe);
//! - `key-down NOME`: aperta uma tecla e não solta (uma tecla "presa");
//!   `release-keys`: solta todas, como quando a janela do `--winit` perde o foco.
//!
//! Desligado por padrão: sem a variável, nada disso existe.

use std::path::PathBuf;
use std::time::Duration;

use smithay::{
    backend::input::ButtonState,
    reexports::calloop::{
        EventLoop,
        timer::{TimeoutAction, Timer},
    },
};

use crate::backend::CalloopData;
use crate::input::{BTN_LEFT, BTN_MIDDLE, BTN_RIGHT};
use crate::state::Clover;
use smithay::backend::input::KeyState;
use smithay::input::keyboard::{FilterResult, Keysym, xkb};
use smithay::utils::SERIAL_COUNTER;

pub fn ctl_path(socket: &std::ffi::OsStr) -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(PathBuf::from(dir).join(format!("clover-ctl-{}", socket.to_string_lossy())))
}

pub fn init(event_loop: &mut EventLoop<CalloopData>, socket: &std::ffi::OsStr) {
    if std::env::var_os("CLOVER_DEBUG_CTL").is_none() {
        return;
    }
    let Some(path) = ctl_path(socket) else { return };
    tracing::info!("debug control file: {}", path.display());
    let res = event_loop.handle().insert_source(
        Timer::from_duration(Duration::from_millis(50)),
        move |_, _, data| {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let _ = std::fs::remove_file(&path);
                for line in text.lines() {
                    data.state.debug_command(line.trim());
                }
            }
            TimeoutAction::ToDuration(Duration::from_millis(50))
        },
    );
    if let Err(e) = res {
        tracing::warn!("debug control: {e}");
    }
}

/// Onde está a tecla `sym` no layout do config: (código da tecla, precisa de Shift).
/// Monta um keymap próprio (o do Smithay só se lê com `unsafe`).
fn find_key(kb: &clover_config::Keyboard, sym: Keysym) -> Option<(u32, bool)> {
    let context = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
    let options = if kb.options.is_empty() {
        None
    } else {
        Some(kb.options.clone())
    };
    let keymap = xkb::Keymap::new_from_names(
        &context,
        "",
        &kb.model,
        &kb.layout,
        &kb.variant,
        options,
        xkb::KEYMAP_COMPILE_NO_FLAGS,
    )?;
    for code in keymap.min_keycode().raw()..=keymap.max_keycode().raw() {
        for level in 0..2 {
            if keymap.key_get_syms_by_level(code.into(), 0, level).contains(&sym) {
                return Some((code, level == 1));
            }
        }
    }
    None
}

impl Clover {
    /// Aperta e solta uma tecla no app em foco (com Shift, se a tecla pedir).
    fn send_key_to_app(&mut self, sym: Keysym) {
        self.send_combo_to_app(sym, &[]);
    }

    /// Aperta e solta `sym` no app em foco segurando os modificadores `mods`
    /// (ex.: `Control_L`, `Shift_L`), como `send-key ctrl+shift+c` nos cenários.
    fn send_combo_to_app(&mut self, sym: Keysym, mods: &[Keysym]) {
        let Some((code, shift)) = find_key(&self.config.input.keyboard, sym) else {
            tracing::warn!("debug: key {sym:?} is not in the keyboard layout");
            return;
        };
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let shift_code = find_key(&self.config.input.keyboard, Keysym::Shift_L).map(|(c, _)| c);
        let time = self.start_time.elapsed().as_millis() as u32;
        let press = |clover: &mut Clover, code: u32, state: KeyState| {
            let serial = SERIAL_COUNTER.next_serial();
            keyboard.input::<(), _>(clover, code.into(), state, serial, time, |_, _, _| {
                FilterResult::Forward
            });
        };
        let mod_codes: Vec<u32> = mods
            .iter()
            .filter_map(|m| find_key(&self.config.input.keyboard, *m).map(|(c, _)| c))
            .collect();
        for &m in &mod_codes {
            press(self, m, KeyState::Pressed);
        }
        if let (true, Some(shift)) = (shift, shift_code) {
            press(self, shift, KeyState::Pressed);
        }
        press(self, code, KeyState::Pressed);
        press(self, code, KeyState::Released);
        if let (true, Some(shift)) = (shift, shift_code) {
            press(self, shift, KeyState::Released);
        }
        for &m in mod_codes.iter().rev() {
            press(self, m, KeyState::Released);
        }
    }

    /// `scroll 15`: um clique da rodinha para baixo (negativo: para cima), pelo mesmo
    /// caminho de uma rodinha de verdade.
    fn debug_scroll(&mut self, distance: f64) {
        let vertical = crate::input::AxisAmount {
            amount: Some(distance),
            clicks_v120: Some(distance / 15.0 * 120.0),
        };
        self.scroll(crate::input::Scroll {
            horizontal: crate::input::AxisAmount::default(),
            vertical,
            source: smithay::backend::input::AxisSource::Wheel,
            time: self.start_time.elapsed().as_millis() as u32,
        });
    }

    /// `key-down Super_L`: aperta a tecla e não solta (finge uma tecla "presa").
    fn debug_key_down(&mut self, name: &str) {
        let sym = xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE);
        let Some((code, _)) = find_key(&self.config.input.keyboard, sym) else {
            tracing::warn!("debug: key {name} is not in the keyboard layout");
            return;
        };
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let time = self.start_time.elapsed().as_millis() as u32;
        let serial = SERIAL_COUNTER.next_serial();
        keyboard.input::<(), _>(self, code.into(), KeyState::Pressed, serial, time, |_, _, _| {
            FilterResult::Forward
        });
    }

    /// `press XF86AudioMute`: a tecla pelo mesmo caminho de uma tecla de verdade.
    fn debug_key_through_filter(&mut self, name: &str, state: KeyState) {
        let sym = xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE);
        let Some((code, _)) = find_key(&self.config.input.keyboard, sym) else {
            tracing::warn!("debug: key {name} is not in the keyboard layout");
            return;
        };
        let time = self.start_time.elapsed().as_millis() as u32;
        self.handle_key(code.into(), state, time);
    }

    /// `combo Mod4+y`: procura o atalho como se as teclas tivessem sido apertadas (os
    /// mesmos conjuntos e a mesma ordem das teclas de verdade) e roda a ação.
    fn debug_combo(&mut self, text: &str) {
        let combo = match clover_config::Combo::parse(text, &self.config.general.mod_key) {
            Ok(combo) => combo,
            Err(e) => return tracing::warn!("debug: {e}"),
        };
        let syms: Vec<Keysym> = combo
            .key
            .iter()
            .map(|name| xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE))
            .collect();
        match self.bindings.find(self.mode, self.key_mode, combo.mods, &syms) {
            Some(action) => self.run(action),
            None => tracing::warn!("debug: no shortcut for {text}"),
        }
    }

    pub fn debug_command(&mut self, line: &str) {
        let (cmd, arg) = line.split_once(' ').unwrap_or((line, ""));
        let now = self.start_time.elapsed().as_millis() as u32;
        match cmd {
            "shot" => self.screenshot_request = Some(PathBuf::from(arg)),
            "move" => {
                let mut it = arg.split_whitespace().filter_map(|v| v.parse::<f64>().ok());
                if let (Some(x), Some(y)) = (it.next(), it.next()) {
                    self.pointer_moved((x, y).into(), now);
                }
            }
            "down" => self.pointer_button(BTN_LEFT, ButtonState::Pressed, now),
            "up" => self.pointer_button(BTN_LEFT, ButtonState::Released, now),
            // Os outros botões (bandeja: menu e ação secundária).
            "right-click" | "middle-click" => {
                let button = if cmd == "right-click" {
                    BTN_RIGHT
                } else {
                    BTN_MIDDLE
                };
                self.pointer_button(button, ButtonState::Pressed, now);
                self.pointer_button(button, ButtonState::Released, now);
            }
            "click" => {
                self.pointer_button(BTN_LEFT, ButtonState::Pressed, now);
                self.pointer_button(BTN_LEFT, ButtonState::Released, now);
            }
            "combo" => self.debug_combo(arg),
            "action" => match clover_config::Action::parse(arg) {
                Ok(a) => self.run(a),
                Err(e) => tracing::warn!("debug: {e}"),
            },
            "exec" => self.spawn(arg),
            "send-key" => {
                // `ctrl+shift+c`: os modificadores antes, a tecla no fim.
                let mut parts: Vec<&str> = arg.split('+').collect();
                let name = parts.pop().unwrap_or("");
                let mods: Vec<Keysym> = parts
                    .iter()
                    .filter_map(|m| match *m {
                        "ctrl" => Some(Keysym::Control_L),
                        "shift" => Some(Keysym::Shift_L),
                        "alt" => Some(Keysym::Alt_L),
                        _ => None,
                    })
                    .collect();
                let sym = xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE);
                self.send_combo_to_app(sym, &mods);
            }
            "send-text" => {
                for c in arg.chars() {
                    self.send_key_to_app(Keysym::from_char(c));
                }
            }
            "scroll" => match arg.trim().parse::<f64>() {
                Ok(distance) => self.debug_scroll(distance),
                Err(_) => tracing::warn!("debug: scroll needs a number"),
            },
            "key-down" => self.debug_key_down(arg),
            // `idle-for 600`: finge 600 s sem teclado nem mouse (apagar, suspender).
            // `activate TITULO valid|invalid`: um pedido de ativação pelo caminho de
            // verdade, com um código do clover (válido) ou um já usado (sem permissão).
            "activate" => self.debug_activate(arg),
            "idle-for" => match arg.trim().parse::<u64>() {
                Ok(seconds) => self.debug_idle_for(seconds),
                Err(_) => tracing::warn!("debug: idle-for needs a number of seconds"),
            },
            // Teclas pelo caminho de verdade (atalhos, tela bloqueada...): `press`
            // aperta e solta; `hold` só aperta (a repetição das teclas de volume);
            // `unhold` solta.
            "press" => {
                self.debug_key_through_filter(arg, KeyState::Pressed);
                self.debug_key_through_filter(arg, KeyState::Released);
            }
            "hold" => self.debug_key_through_filter(arg, KeyState::Pressed),
            "unhold" => self.debug_key_through_filter(arg, KeyState::Released),
            // O mesmo que a janela do `--winit` perder o foco.
            "release-keys" => self.release_all_keys(),
            "hold-mod" => self.debug_modifier_held = true,
            "release-mod" => {
                self.debug_modifier_held = false;
                self.finish_switch();
            }
            "type" => {
                for c in arg.chars() {
                    if self.is_locked() {
                        self.lock_key(Keysym::from_char(c), Some(c));
                    } else if self.popup.is_some() {
                        self.popup_key(Keysym::from_char(c), Some(c));
                    } else {
                        self.start_menu_key(Keysym::from_char(c), Some(c));
                    }
                }
            }
            "key" => {
                let sym = xkb::keysym_from_name(arg, xkb::KEYSYM_CASE_INSENSITIVE);
                if self.is_locked() {
                    self.lock_key(sym, None);
                } else if self.popup.is_some() {
                    self.popup_key(sym, None);
                } else {
                    self.start_menu_key(sym, None);
                }
            }
            "" => {}
            _ => tracing::warn!("debug: unknown command '{line}'"),
        }
        self.dirty = true;
    }
}

impl Clover {
    /// `activate TITULO valid|invalid` (ver `handlers/xdg_activation.rs`).
    fn debug_activate(&mut self, arg: &str) {
        use smithay::wayland::xdg_activation::{XdgActivationHandler, XdgActivationToken};
        let Some((title, kind)) = arg.trim().rsplit_once(' ') else {
            tracing::warn!("debug: activate needs TITLE valid|invalid");
            return;
        };
        let window = self
            .windows
            .iter()
            .find(|w| crate::window_data::title_of(w) == title)
            .cloned();
        let Some(surface) = window.and_then(|w| w.toplevel().map(|t| t.wl_surface().clone())) else {
            tracing::warn!("debug: no window titled '{title}'");
            return;
        };
        let token = self.new_activation_token();
        if kind == "invalid" {
            // Já usado uma vez: o segundo pedido não tem permissão.
            self.used_activation_tokens.insert(token.clone());
        }
        let token = XdgActivationToken::from(token);
        let Some(data) = self.xdg_activation_state.data_for_token(&token).cloned() else {
            return;
        };
        self.request_activation(token, data, surface);
    }
}
