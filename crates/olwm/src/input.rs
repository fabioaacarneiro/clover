//! Teclado (atalhos) e mouse (foco, barra de título, bordas).

use std::time::{Duration, Instant};

use olwm_config::{Action, Config, KeySet, Mods, WmMode};
use olwm_draw::deco::Button;
use smithay::{
    backend::input::{
        AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputBackend, InputEvent, KeyState,
        KeyboardKeyEvent, PointerAxisEvent, PointerButtonEvent,
    },
    desktop::WindowSurfaceType,
    input::{
        keyboard::{FilterResult, Keysym, KeysymHandle, ModifiersState, xkb},
        pointer::{AxisFrame, ButtonEvent, GrabStartData, MotionEvent},
    },
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    utils::{Logical, Point, SERIAL_COUNTER},
};

use crate::frame::Hit;
use crate::state::Olwm;

const BTN_LEFT: u32 = 0x110;
const BTN_RIGHT: u32 = 0x111;
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// Um atalho pronto para comparar com as teclas.
#[derive(Clone, Debug)]
pub struct Binding {
    pub mods: Mods,
    /// `None` = só o modificador, tocado e solto.
    pub key: Option<Keysym>,
    pub action: Action,
}

/// Atalhos de cada conjunto, já com os keysyms do xkb.
#[derive(Clone, Debug, Default)]
pub struct Bindings {
    pub global: Vec<Binding>,
    pub float: Vec<Binding>,
    pub tiling: Vec<Binding>,
    pub resize: Vec<Binding>,
}

/// Nome de tecla do xkb → keysym (aceita maiúsculas/minúsculas trocadas).
fn keysym(name: &str) -> Option<Keysym> {
    let k = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
    if k.raw() != 0 {
        return Some(k);
    }
    let k = xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE);
    (k.raw() != 0).then_some(k)
}

impl Bindings {
    pub fn from_config(cfg: &Config) -> (Self, Vec<String>) {
        let mut errors = Vec::new();
        let mut build = |set| {
            let (list, errs) = cfg.bindings(set);
            errors.extend(errs);
            list.into_iter()
                .filter_map(|(combo, action)| {
                    let key = match &combo.key {
                        None => None,
                        Some(name) => match keysym(name) {
                            Some(k) => Some(k),
                            None => {
                                errors.push(format!("keys: unknown key '{name}' in '{combo}'"));
                                return None;
                            }
                        },
                    };
                    Some(Binding {
                        mods: combo.mods,
                        key,
                        action,
                    })
                })
                .collect::<Vec<_>>()
        };
        let b = Self {
            global: build(KeySet::Global),
            float: build(KeySet::Float),
            tiling: build(KeySet::Tiling),
            resize: build(KeySet::Resize),
        };
        (b, errors)
    }

    /// Atalho para a tecla `syms` com os modificadores `mods` (o conjunto do modo
    /// atual vence o global).
    pub fn find(&self, mode: WmMode, key_mode: Option<&str>, mods: Mods, syms: &[Keysym]) -> Option<Action> {
        let sets: Vec<&Vec<Binding>> = match (key_mode, mode) {
            (Some("resize"), _) => vec![&self.resize],
            (_, WmMode::Float) => vec![&self.float, &self.global],
            (_, WmMode::Tiling) => vec![&self.tiling, &self.global],
        };
        sets.into_iter().flatten().find_map(|b| {
            let hit = b.mods == mods
                && match b.key {
                    Some(k) => syms.contains(&k),
                    None => syms.is_empty(),
                };
            hit.then(|| b.action.clone())
        })
    }
}

fn mods_of(m: &ModifiersState) -> Mods {
    Mods {
        logo: m.logo,
        alt: m.alt,
        ctrl: m.ctrl,
        shift: m.shift,
    }
}

fn is_logo(syms: &[Keysym]) -> bool {
    syms.iter()
        .any(|s| *s == Keysym::Super_L || *s == Keysym::Super_R)
}

impl Olwm {
    pub fn process_input_event<I: InputBackend>(&mut self, event: InputEvent<I>) {
        match event {
            InputEvent::Keyboard { event } => self.on_key::<I>(event),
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
                self.pointer_button(event.button_code(), event.state(), event.time_msec())
            }
            InputEvent::PointerAxis { event } => self.on_axis::<I>(event),
            _ => {}
        }
    }

    fn on_key<I: InputBackend>(&mut self, event: I::KeyboardKeyEvent) {
        let Some(keyboard) = self.seat.get_keyboard() else {
            return;
        };
        let serial = SERIAL_COUNTER.next_serial();
        let time = Event::time_msec(&event);
        let code = event.key_code();
        let state = event.state();
        let action = keyboard.input::<Action, _>(self, code, state, serial, time, |st, mods, handle| {
            st.filter_key(code.raw(), state, mods, &handle)
        });
        if let Some(action) = action {
            self.run(action);
        }
    }

    /// Decide se a tecla vira atalho ou vai para o app.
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
                if is_logo(syms) {
                    self.logo_tap = true;
                    return FilterResult::Forward;
                }
                self.logo_tap = false;
                if let Some(action) =
                    self.bindings
                        .find(self.mode, self.key_mode.as_deref(), mods_of(mods), syms)
                {
                    self.suppressed_keys.insert(code);
                    return FilterResult::Intercept(action);
                }
                FilterResult::Forward
            }
            KeyState::Released => {
                if self.suppressed_keys.remove(&code) {
                    return FilterResult::Intercept(Action::Nop);
                }
                if is_logo(syms) && std::mem::take(&mut self.logo_tap) {
                    let only_logo = Mods {
                        logo: true,
                        ..Mods::default()
                    };
                    if let Some(a) = self
                        .bindings
                        .find(self.mode, self.key_mode.as_deref(), only_logo, &[])
                    {
                        return FilterResult::Intercept(a);
                    }
                }
                FilterResult::Forward
            }
        }
    }

    /// Superfície do app sob o mouse (sem contar as molduras do olwm).
    pub fn surface_under(&self, p: Point<f64, Logical>) -> Option<(WlSurface, Point<f64, Logical>)> {
        let (window, hit) = self.frame_at(p)?;
        if hit != Hit::Content {
            return None;
        }
        let loc = self.space.element_location(&window)?;
        let render_loc = loc - window.geometry().loc;
        window
            .surface_under(p - render_loc.to_f64(), WindowSurfaceType::ALL)
            .map(|(s, sp)| (s, (sp + render_loc).to_f64()))
    }

    pub fn pointer_moved(&mut self, pos: Point<f64, Logical>, time: u32) {
        self.pointer_location = pos;
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        if !pointer.is_grabbed() {
            let hover = match self.frame_at(pos) {
                Some((w, Hit::Button(b))) => Some((w, b)),
                _ => None,
            };
            if hover != self.hover {
                self.hover = hover;
                self.dirty = true;
            }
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

    pub fn pointer_button(&mut self, button: u32, state: ButtonState, time: u32) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let serial = SERIAL_COUNTER.next_serial();
        let pos = self.pointer_location;
        self.logo_tap = false;

        // Grab a iniciar depois de entregar o clique (mover/redimensionar).
        enum Start {
            Move(smithay::desktop::Window),
            Resize(smithay::desktop::Window, crate::grabs::ResizeEdge),
        }
        let mut start = None;

        if state == ButtonState::Pressed && !pointer.is_grabbed() {
            let main_mod = self
                .seat
                .get_keyboard()
                .map(|k| k.modifier_state())
                .unwrap_or_default();
            let mod_down = mod_pressed(&main_mod, &self.config.general.mod_key);
            match self.frame_at(pos) {
                Some((w, hit)) => {
                    self.focus_window(Some(&w));
                    // Mod + arrastar: move (esquerdo) ou redimensiona (direito), como no i3.
                    if mod_down && (button == BTN_LEFT || button == BTN_RIGHT) {
                        start = Some(if button == BTN_LEFT {
                            Start::Move(w)
                        } else {
                            let edges = quadrant_edges(self, &w, pos);
                            Start::Resize(w, edges)
                        });
                    } else if button == BTN_LEFT {
                        match hit {
                            Hit::Content => {}
                            Hit::Button(b) => {
                                self.pressed = Some((w, b));
                                self.dirty = true;
                            }
                            Hit::Title => {
                                let now = Instant::now();
                                let double = self
                                    .last_title_click
                                    .take()
                                    .is_some_and(|(lw, t)| lw == w && now - t < DOUBLE_CLICK);
                                if double {
                                    self.toggle_maximize(&w);
                                } else {
                                    self.last_title_click = Some((w.clone(), now));
                                    start = Some(Start::Move(w));
                                }
                            }
                            Hit::Edge(edges) => start = Some(Start::Resize(w, edges)),
                        }
                    }
                }
                // Clique na área de trabalho: nenhuma janela ativa (como no Windows).
                None => self.focus_window(None),
            }
        }

        if state == ButtonState::Released
            && button == BTN_LEFT
            && let Some((w, b)) = self.pressed.take()
        {
            if self.hover.as_ref() == Some(&(w.clone(), b)) {
                match b {
                    Button::Close => self.close(&w),
                    Button::Maximize => self.toggle_maximize(&w),
                    Button::Minimize => self.minimize(&w),
                }
            }
            self.dirty = true;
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

        if let Some(s) = start {
            let data = GrabStartData {
                focus: None,
                button,
                location: pos,
            };
            match s {
                Start::Move(w) => self.start_move(w, data, serial),
                Start::Resize(w, edges) => self.start_resize(w, data, edges, serial),
            }
        }
    }

    fn on_axis<I: InputBackend>(&mut self, event: I::PointerAxisEvent) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let source = event.source();
        let amount = |axis| {
            event
                .amount(axis)
                .unwrap_or_else(|| event.amount_v120(axis).unwrap_or(0.0) * 15.0 / 120.0)
        };
        let mut frame = AxisFrame::new(event.time_msec()).source(source);
        for axis in [Axis::Horizontal, Axis::Vertical] {
            let value = amount(axis);
            if value != 0.0 {
                frame = frame.value(axis, value);
                if let Some(discrete) = event.amount_v120(axis) {
                    frame = frame.v120(axis, discrete as i32);
                }
            } else if source == AxisSource::Finger && event.amount(axis) == Some(0.0) {
                frame = frame.stop(axis);
            }
        }
        pointer.axis(self, frame);
        pointer.frame(self);
    }
}

/// A tecla modificadora principal (`general.mod`) está apertada.
fn mod_pressed(m: &ModifiersState, name: &str) -> bool {
    match name.to_ascii_lowercase().as_str() {
        "mod1" | "alt" => m.alt,
        "ctrl" | "control" => m.ctrl,
        "shift" => m.shift,
        _ => m.logo,
    }
}

/// Mod + botão direito: puxa o canto mais perto do mouse (como no i3).
fn quadrant_edges(
    state: &Olwm,
    w: &smithay::desktop::Window,
    p: Point<f64, Logical>,
) -> crate::grabs::ResizeEdge {
    use crate::grabs::ResizeEdge;
    let Some(loc) = state.space.element_location(w) else {
        return ResizeEdge::BOTTOM_RIGHT;
    };
    let size = w.geometry().size;
    let mut e = ResizeEdge::empty();
    e |= if p.x < loc.x as f64 + size.w as f64 / 2.0 {
        ResizeEdge::LEFT
    } else {
        ResizeEdge::RIGHT
    };
    e |= if p.y < loc.y as f64 + size.h as f64 / 2.0 {
        ResizeEdge::TOP
    } else {
        ResizeEdge::BOTTOM
    };
    e
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn find_bindings() {
        let (b, errors) = Bindings::from_config(&Config::default());
        assert!(errors.is_empty(), "{errors:?}");
        let logo = Mods {
            logo: true,
            ..Mods::default()
        };
        let logo_shift = Mods { shift: true, ..logo };
        let alt = Mods {
            alt: true,
            ..Mods::default()
        };
        let q = xkb::keysym_from_name("q", 0);
        let ret = Keysym::Return;
        let f4 = Keysym::F4;
        let up = Keysym::Up;
        // i3 no tiling.
        assert_eq!(b.find(WmMode::Tiling, None, logo_shift, &[q]), Some(Action::Kill));
        assert!(matches!(
            b.find(WmMode::Tiling, None, logo, &[ret]),
            Some(Action::Exec(_))
        ));
        assert_eq!(
            b.find(WmMode::Tiling, None, logo, &[up]),
            Some(Action::Focus(olwm_config::Dir::Up))
        );
        // Windows 10 no float.
        assert_eq!(b.find(WmMode::Float, None, alt, &[f4]), Some(Action::Kill));
        assert_eq!(
            b.find(WmMode::Float, None, logo, &[up]),
            Some(Action::MaximizeToggle)
        );
        assert_eq!(b.find(WmMode::Float, None, logo_shift, &[q]), None);
        // Globais nos dois.
        let t = xkb::keysym_from_name("t", 0);
        for mode in [WmMode::Float, WmMode::Tiling] {
            assert_eq!(
                b.find(mode, None, logo_shift, &[t]),
                Some(Action::LayoutMode(olwm_config::ModeArg::Toggle))
            );
            assert_eq!(b.find(mode, None, logo, &[]), Some(Action::StartMenu));
        }
        // Modo resize do i3.
        let esc = Keysym::Escape;
        assert_eq!(
            b.find(WmMode::Tiling, Some("resize"), Mods::default(), &[esc]),
            Some(Action::Mode("default".into()))
        );
    }

    #[test]
    fn unknown_key_reported() {
        let cfg = Config::load_str(
            r#"return { keys = { float = { ["Mod+NoSuchKey"] = "kill" } } }"#,
            "t",
        );
        let (_, errors) = Bindings::from_config(&cfg);
        assert_eq!(errors.len(), 1, "{errors:?}");
    }
}
