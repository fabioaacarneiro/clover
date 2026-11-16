//! Arrastar janelas (pela barra de título) e redimensionar (pelas bordas).

use smithay::{
    desktop::Window,
    input::pointer::{
        AxisFrame, ButtonEvent, GestureHoldBeginEvent, GestureHoldEndEvent, GesturePinchBeginEvent,
        GesturePinchEndEvent, GesturePinchUpdateEvent, GestureSwipeBeginEvent, GestureSwipeEndEvent,
        GestureSwipeUpdateEvent, GrabStartData, MotionEvent, PointerGrab, PointerInnerHandle,
        RelativeMotionEvent,
    },
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel, wayland_server::protocol::wl_surface::WlSurface,
    },
    utils::{Logical, Point, Rectangle, Size},
    wayland::{compositor::with_states, shell::xdg::SurfaceCachedState},
};

use crate::frame::{ResizeState, with_data};
use crate::state::Olwm;

bitflags::bitflags! {
    /// Lados sendo puxados (mesmos valores do `xdg_toplevel.resize_edge`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ResizeEdge: u32 {
        const TOP = 0b0001;
        const BOTTOM = 0b0010;
        const LEFT = 0b0100;
        const RIGHT = 0b1000;
        const TOP_LEFT = Self::TOP.bits() | Self::LEFT.bits();
        const BOTTOM_LEFT = Self::BOTTOM.bits() | Self::LEFT.bits();
        const TOP_RIGHT = Self::TOP.bits() | Self::RIGHT.bits();
        const BOTTOM_RIGHT = Self::BOTTOM.bits() | Self::RIGHT.bits();
    }
}

impl From<xdg_toplevel::ResizeEdge> for ResizeEdge {
    fn from(x: xdg_toplevel::ResizeEdge) -> Self {
        Self::from_bits_truncate(x as u32)
    }
}

const BTN_LEFT: u32 = 0x110;

/// Repassa ao app os eventos que não interessam ao arrasto (gestos, rolagem...).
macro_rules! forward_rest {
    () => {
        fn relative_motion(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            focus: Option<(WlSurface, Point<f64, Logical>)>,
            event: &RelativeMotionEvent,
        ) {
            handle.relative_motion(data, focus, event);
        }
        fn axis(&mut self, data: &mut Olwm, handle: &mut PointerInnerHandle<'_, Olwm>, details: AxisFrame) {
            handle.axis(data, details)
        }
        fn frame(&mut self, data: &mut Olwm, handle: &mut PointerInnerHandle<'_, Olwm>) {
            handle.frame(data);
        }
        fn gesture_swipe_begin(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            event: &GestureSwipeBeginEvent,
        ) {
            handle.gesture_swipe_begin(data, event)
        }
        fn gesture_swipe_update(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            event: &GestureSwipeUpdateEvent,
        ) {
            handle.gesture_swipe_update(data, event)
        }
        fn gesture_swipe_end(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            event: &GestureSwipeEndEvent,
        ) {
            handle.gesture_swipe_end(data, event)
        }
        fn gesture_pinch_begin(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            event: &GesturePinchBeginEvent,
        ) {
            handle.gesture_pinch_begin(data, event)
        }
        fn gesture_pinch_update(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            event: &GesturePinchUpdateEvent,
        ) {
            handle.gesture_pinch_update(data, event)
        }
        fn gesture_pinch_end(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            event: &GesturePinchEndEvent,
        ) {
            handle.gesture_pinch_end(data, event)
        }
        fn gesture_hold_begin(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            event: &GestureHoldBeginEvent,
        ) {
            handle.gesture_hold_begin(data, event)
        }
        fn gesture_hold_end(
            &mut self,
            data: &mut Olwm,
            handle: &mut PointerInnerHandle<'_, Olwm>,
            event: &GestureHoldEndEvent,
        ) {
            handle.gesture_hold_end(data, event)
        }
        fn start_data(&self) -> &GrabStartData<Olwm> {
            &self.start_data
        }
    };
}

pub struct MoveGrab {
    pub start_data: GrabStartData<Olwm>,
    pub window: Window,
    pub initial_loc: Point<i32, Logical>,
    /// Já passou de alguns pixels (um clique parado não move nem restaura).
    pub started: bool,
}

impl PointerGrab<Olwm> for MoveGrab {
    fn motion(
        &mut self,
        data: &mut Olwm,
        handle: &mut PointerInnerHandle<'_, Olwm>,
        _focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        // Durante o arrasto nenhum app recebe o mouse.
        handle.motion(data, None, event);
        data.pointer_location = event.location;
        let delta = event.location - self.start_data.location;
        if !self.started {
            if delta.x.abs() < 4.0 && delta.y.abs() < 4.0 {
                return;
            }
            self.started = true;
            // Arrastar uma janela maximizada: ela volta ao tamanho de antes, com o
            // mouse no mesmo ponto proporcional da barra (como no Windows 10).
            if let Some(loc) = data.unmaximize_for_drag(&self.window, self.start_data.location) {
                self.initial_loc = loc;
            }
        }
        let mut loc = (self.initial_loc.to_f64() + delta).to_i32_round::<i32>();
        // A barra de título nunca sai pelo topo da tela (senão não dá para pegar de volta).
        let area = data.work_area_at(event.location);
        let (t, _) = crate::frame::deco_sizes(&self.window, &data.config.theme);
        loc.y = loc.y.max(area.loc.y + t);
        data.space.map_element(self.window.clone(), loc, true);
        data.dirty = true;
    }

    fn button(&mut self, data: &mut Olwm, handle: &mut PointerInnerHandle<'_, Olwm>, event: &ButtonEvent) {
        handle.button(data, event);
        if handle.current_pressed().is_empty() {
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    forward_rest!();

    fn unset(&mut self, _data: &mut Olwm) {}
}

pub struct ResizeGrab {
    pub start_data: GrabStartData<Olwm>,
    pub window: Window,
    pub edges: ResizeEdge,
    pub initial: Rectangle<i32, Logical>,
    last_size: Size<i32, Logical>,
}

impl ResizeGrab {
    pub fn start(
        start_data: GrabStartData<Olwm>,
        window: Window,
        edges: ResizeEdge,
        initial: Rectangle<i32, Logical>,
    ) -> Self {
        with_data(&window, |d| d.resize = ResizeState::Resizing { edges, initial });
        if let Some(t) = window.toplevel() {
            t.with_pending_state(|s| {
                s.states.set(xdg_toplevel::State::Resizing);
            });
            t.send_pending_configure();
        }
        Self {
            start_data,
            window,
            edges,
            initial,
            last_size: initial.size,
        }
    }
}

/// Novo tamanho pelo deslocamento do mouse, dentro dos limites do app.
pub fn resized(
    initial: Size<i32, Logical>,
    edges: ResizeEdge,
    delta: Point<f64, Logical>,
    min: Size<i32, Logical>,
    max: Size<i32, Logical>,
) -> Size<i32, Logical> {
    let (mut w, mut h) = (initial.w as f64, initial.h as f64);
    if edges.contains(ResizeEdge::LEFT) {
        w -= delta.x;
    } else if edges.contains(ResizeEdge::RIGHT) {
        w += delta.x;
    }
    if edges.contains(ResizeEdge::TOP) {
        h -= delta.y;
    } else if edges.contains(ResizeEdge::BOTTOM) {
        h += delta.y;
    }
    // Mínimo do olwm: os três botões e um pouco de título sempre cabem.
    let min_w = min.w.max(180);
    let min_h = min.h.max(40);
    let max_w = if max.w == 0 { i32::MAX } else { max.w };
    let max_h = if max.h == 0 { i32::MAX } else { max.h };
    Size::from((
        (w as i32).clamp(min_w, max_w.max(min_w)),
        (h as i32).clamp(min_h, max_h.max(min_h)),
    ))
}

impl PointerGrab<Olwm> for ResizeGrab {
    fn motion(
        &mut self,
        data: &mut Olwm,
        handle: &mut PointerInnerHandle<'_, Olwm>,
        _focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        handle.motion(data, None, event);
        data.pointer_location = event.location;
        let Some(toplevel) = self.window.toplevel() else {
            handle.unset_grab(self, data, event.serial, event.time, true);
            return;
        };
        let (min, max) = with_states(toplevel.wl_surface(), |states| {
            let mut guard = states.cached_state.get::<SurfaceCachedState>();
            let cur = guard.current();
            (cur.min_size, cur.max_size)
        });
        let delta = event.location - self.start_data.location;
        self.last_size = resized(self.initial.size, self.edges, delta, min, max);
        toplevel.with_pending_state(|s| {
            s.states.set(xdg_toplevel::State::Resizing);
            s.size = Some(self.last_size);
        });
        toplevel.send_pending_configure();
    }

    fn button(&mut self, data: &mut Olwm, handle: &mut PointerInnerHandle<'_, Olwm>, event: &ButtonEvent) {
        handle.button(data, event);
        if !handle.current_pressed().contains(&BTN_LEFT) && !handle.current_pressed().contains(&0x111) {
            handle.unset_grab(self, data, event.serial, event.time, true);
            if let Some(t) = self.window.toplevel() {
                t.with_pending_state(|s| {
                    s.states.unset(xdg_toplevel::State::Resizing);
                    s.size = Some(self.last_size);
                });
                t.send_pending_configure();
            }
            let (edges, initial) = (self.edges, self.initial);
            with_data(&self.window, |d| {
                d.resize = ResizeState::WaitingLastCommit { edges, initial }
            });
        }
    }

    forward_rest!();

    fn unset(&mut self, _data: &mut Olwm) {}
}

/// No quadro do app durante/depois do redimensionamento: se puxou por cima ou pela
/// esquerda, a posição muda junto (o lado oposto fica parado).
pub fn handle_resize_commit(state: &mut Olwm, window: &Window) {
    let rs = with_data(window, |d| d.resize);
    let (edges, initial, done) = match rs {
        ResizeState::Idle => return,
        ResizeState::Resizing { edges, initial } => (edges, initial, false),
        ResizeState::WaitingLastCommit { edges, initial } => (edges, initial, true),
    };
    if done {
        with_data(window, |d| d.resize = ResizeState::Idle);
    }
    let Some(mut loc) = state.space.element_location(window) else {
        return;
    };
    let size = window.geometry().size;
    if edges.intersects(ResizeEdge::LEFT) {
        loc.x = initial.loc.x + (initial.size.w - size.w);
    }
    if edges.intersects(ResizeEdge::TOP) {
        loc.y = initial.loc.y + (initial.size.h - size.h);
    }
    if edges.intersects(ResizeEdge::TOP_LEFT) {
        state.space.map_element(window.clone(), loc, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resize_math() {
        let s = Size::from((400, 300));
        let none = Size::from((0, 0));
        let d = |x: f64, y: f64| Point::<f64, Logical>::from((x, y));
        assert_eq!(
            resized(s, ResizeEdge::RIGHT, d(50.0, 99.0), none, none),
            Size::from((450, 300))
        );
        assert_eq!(
            resized(s, ResizeEdge::LEFT, d(50.0, 0.0), none, none),
            Size::from((350, 300))
        );
        assert_eq!(
            resized(s, ResizeEdge::TOP_LEFT, d(-10.0, -20.0), none, none),
            Size::from((410, 320))
        );
        assert_eq!(
            resized(s, ResizeEdge::BOTTOM, d(0.0, -1000.0), none, none),
            Size::from((400, 40))
        );
        // Limites do app.
        let min = Size::from((300, 200));
        let max = Size::from((500, 0));
        assert_eq!(
            resized(s, ResizeEdge::RIGHT, d(500.0, 0.0), min, max),
            Size::from((500, 300))
        );
        assert_eq!(
            resized(s, ResizeEdge::RIGHT, d(-500.0, 0.0), min, max),
            Size::from((300, 300))
        );
    }
}
