//! Arrastar janelas (mover) e redimensionar com o mouse.
//!
//! No Smithay, um *grab* é um objeto que "segura" o mouse: enquanto ele existe, os
//! eventos do mouse vão para ele (e não para os apps). O grab termina quando o botão
//! é solto (`unset_grab`).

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

use crate::decorations::{ResizeEdge, frame_sizes};
use crate::snap::{SnapZone, zone_at, zone_rect};
use crate::state::Clover;
use crate::window_data::{ResizeState, is_maximized, with_data};

/// Quanto o mouse precisa andar para um clique virar arrasto.
const DRAG_THRESHOLD: f64 = 4.0;

/// O que o grab está fazendo.
pub enum GrabKind {
    Move {
        /// Posição do conteúdo quando o arrasto começou.
        initial_loc: Point<i32, Logical>,
        /// Já andou o suficiente (um clique parado não move nem restaura).
        started: bool,
        /// Posição e tamanho quando o arrasto começou de verdade (para o encaixe).
        before: Option<Rectangle<i32, Logical>>,
        /// Zona de encaixe com o mouse em cima agora (Aero Snap).
        zone: Option<SnapZone>,
    },
    Resize {
        edges: ResizeEdge,
        /// Posição e tamanho do conteúdo quando começou.
        initial: Rectangle<i32, Logical>,
        /// Último tamanho pedido ao app.
        last_size: Size<i32, Logical>,
    },
}

/// Um arrasto de janela com o mouse.
pub struct WindowGrab {
    pub start_data: GrabStartData<Clover>,
    pub window: Window,
    pub kind: GrabKind,
}

impl WindowGrab {
    pub fn moving(
        start_data: GrabStartData<Clover>,
        window: Window,
        initial_loc: Point<i32, Logical>,
    ) -> Self {
        let kind = GrabKind::Move {
            initial_loc,
            started: false,
            before: None,
            zone: None,
        };
        Self {
            start_data,
            window,
            kind,
        }
    }

    pub fn resizing(
        start_data: GrabStartData<Clover>,
        window: Window,
        edges: ResizeEdge,
        initial: Rectangle<i32, Logical>,
    ) -> Self {
        with_data(&window, |d| d.resize = ResizeState::Resizing { edges, initial });
        if let Some(toplevel) = window.toplevel() {
            toplevel.with_pending_state(|s| {
                s.states.set(xdg_toplevel::State::Resizing);
            });
            toplevel.send_pending_configure();
        }
        let kind = GrabKind::Resize {
            edges,
            initial,
            last_size: initial.size,
        };
        Self {
            start_data,
            window,
            kind,
        }
    }

    /// Mouse andou durante "mover".
    fn on_move(&mut self, data: &mut Clover, location: Point<f64, Logical>) {
        let GrabKind::Move {
            initial_loc,
            started,
            before,
            zone,
        } = &mut self.kind
        else {
            return;
        };
        let delta = location - self.start_data.location;
        if !*started {
            if delta.x.abs() < DRAG_THRESHOLD && delta.y.abs() < DRAG_THRESHOLD {
                return;
            }
            *started = true;
            // Arrastar uma janela maximizada ou encaixada: ela volta ao tamanho de antes.
            if let Some(loc) = data.restore_for_drag(&self.window, self.start_data.location) {
                *initial_loc = loc;
            }
            *before = Some(Rectangle::new(*initial_loc, self.window.geometry().size));
        }
        let mut loc = (initial_loc.to_f64() + delta).to_i32_round::<i32>();
        // A barra de título nunca sai pelo topo da tela (senão não dá para pegar de volta).
        let area = data.work_area_at(location);
        let title = frame_sizes(&self.window, &data.config.theme).title;
        loc.y = loc.y.max(area.loc.y + title);
        data.space.map_element(self.window.clone(), loc, true);
        // Aero Snap: o contorno mostra onde a janela vai encaixar ao soltar.
        *zone = if data.config.float.snap {
            zone_at(location, area)
        } else {
            None
        };
        data.snap_preview = zone.map(|z| zone_rect(z, area));
        data.dirty = true;
    }

    /// Mouse andou durante "redimensionar": pede ao app o tamanho novo.
    fn on_resize(&mut self, location: Point<f64, Logical>) {
        let GrabKind::Resize {
            edges,
            initial,
            last_size,
        } = &mut self.kind
        else {
            return;
        };
        let Some(toplevel) = self.window.toplevel() else {
            return;
        };
        let (min, max) = with_states(toplevel.wl_surface(), |states| {
            let mut cached = states.cached_state.get::<SurfaceCachedState>();
            let current = cached.current();
            (current.min_size, current.max_size)
        });
        let delta = location - self.start_data.location;
        *last_size = resized(initial.size, *edges, delta, min, max);
        let size = *last_size;
        toplevel.with_pending_state(|s| {
            s.states.set(xdg_toplevel::State::Resizing);
            s.size = Some(size);
        });
        toplevel.send_pending_configure();
    }

    /// O grab acabou (botão solto ou janela saiu da tela).
    fn finish(&mut self, data: &mut Clover) {
        match self.kind {
            GrabKind::Move { zone, before, .. } => {
                data.snap_preview = None;
                data.dirty = true;
                if let (Some(zone), Some(before)) = (zone, before) {
                    data.snap_window(&self.window, zone, before);
                }
            }
            GrabKind::Resize {
                edges,
                initial,
                last_size,
            } => {
                if let Some(toplevel) = self.window.toplevel() {
                    toplevel.with_pending_state(|s| {
                        s.states.unset(xdg_toplevel::State::Resizing);
                        s.size = Some(last_size);
                    });
                    toplevel.send_pending_configure();
                }
                with_data(&self.window, |d| {
                    d.resize = ResizeState::WaitingLastCommit { edges, initial }
                });
            }
        }
    }

    /// A janela foi minimizada, fechada ou maximizada no meio do arrasto (ex.: um
    /// atalho apertado enquanto arrasta): o arrasto acaba.
    fn window_gone(&self, data: &Clover) -> bool {
        if data.space.element_location(&self.window).is_none() {
            return true;
        }
        match self.kind {
            GrabKind::Resize { .. } => is_maximized(&self.window),
            // Antes de andar, a janela pode estar maximizada: o arrasto a restaura.
            GrabKind::Move { started, .. } => started && is_maximized(&self.window),
        }
    }

    fn is_resize(&self) -> bool {
        matches!(self.kind, GrabKind::Resize { .. })
    }
}

/// Novo tamanho pelo deslocamento do mouse, dentro dos limites do app
/// (`min`/`max` com 0 = sem limite).
pub fn resized(
    initial: Size<i32, Logical>,
    edges: ResizeEdge,
    delta: Point<f64, Logical>,
    min: Size<i32, Logical>,
    max: Size<i32, Logical>,
) -> Size<i32, Logical> {
    let mut w = initial.w as f64;
    let mut h = initial.h as f64;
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
    // Mínimo do clover: os três botões e um pouco de título sempre cabem.
    let min_w = min.w.max(180);
    let min_h = min.h.max(40);
    let max_w = if max.w == 0 { i32::MAX } else { max.w.max(min_w) };
    let max_h = if max.h == 0 { i32::MAX } else { max.h.max(min_h) };
    Size::from(((w as i32).clamp(min_w, max_w), (h as i32).clamp(min_h, max_h)))
}

impl PointerGrab<Clover> for WindowGrab {
    fn motion(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        _focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &MotionEvent,
    ) {
        // Durante o arrasto nenhum app recebe o mouse (foco `None`).
        handle.motion(data, None, event);
        data.pointer_location = event.location;
        if self.window_gone(data) {
            // Saiu da tela no meio do arrasto: nada de encaixar.
            if let GrabKind::Move { zone, .. } = &mut self.kind {
                *zone = None;
            }
            self.finish(data);
            handle.unset_grab(self, data, event.serial, event.time, true);
            return;
        }
        if self.is_resize() {
            self.on_resize(event.location);
        } else {
            self.on_move(data, event.location);
        }
    }

    fn button(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &ButtonEvent,
    ) {
        handle.button(data, event);
        // Soltou todos os botões: fim do arrasto.
        if handle.current_pressed().is_empty() {
            self.finish(data);
            handle.unset_grab(self, data, event.serial, event.time, true);
        }
    }

    // Os eventos abaixo não interessam ao arrasto: só repassamos.

    fn relative_motion(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        focus: Option<(WlSurface, Point<f64, Logical>)>,
        event: &RelativeMotionEvent,
    ) {
        handle.relative_motion(data, focus, event);
    }

    fn axis(&mut self, data: &mut Clover, handle: &mut PointerInnerHandle<'_, Clover>, details: AxisFrame) {
        handle.axis(data, details)
    }

    fn frame(&mut self, data: &mut Clover, handle: &mut PointerInnerHandle<'_, Clover>) {
        handle.frame(data);
    }

    fn gesture_swipe_begin(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &GestureSwipeBeginEvent,
    ) {
        handle.gesture_swipe_begin(data, event)
    }

    fn gesture_swipe_update(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &GestureSwipeUpdateEvent,
    ) {
        handle.gesture_swipe_update(data, event)
    }

    fn gesture_swipe_end(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &GestureSwipeEndEvent,
    ) {
        handle.gesture_swipe_end(data, event)
    }

    fn gesture_pinch_begin(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &GesturePinchBeginEvent,
    ) {
        handle.gesture_pinch_begin(data, event)
    }

    fn gesture_pinch_update(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &GesturePinchUpdateEvent,
    ) {
        handle.gesture_pinch_update(data, event)
    }

    fn gesture_pinch_end(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &GesturePinchEndEvent,
    ) {
        handle.gesture_pinch_end(data, event)
    }

    fn gesture_hold_begin(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &GestureHoldBeginEvent,
    ) {
        handle.gesture_hold_begin(data, event)
    }

    fn gesture_hold_end(
        &mut self,
        data: &mut Clover,
        handle: &mut PointerInnerHandle<'_, Clover>,
        event: &GestureHoldEndEvent,
    ) {
        handle.gesture_hold_end(data, event)
    }

    fn start_data(&self) -> &GrabStartData<Clover> {
        &self.start_data
    }

    fn unset(&mut self, _data: &mut Clover) {}
}

/// No quadro do app durante/depois do redimensionamento: se puxou por cima ou pela
/// esquerda, a posição muda junto (o lado oposto fica parado).
pub fn handle_resize_commit(state: &mut Clover, window: &Window) {
    let (edges, initial, finished) = match with_data(window, |d| d.resize) {
        ResizeState::Idle => return,
        ResizeState::Resizing { edges, initial } => (edges, initial, false),
        ResizeState::WaitingLastCommit { edges, initial } => (edges, initial, true),
    };
    if finished {
        with_data(window, |d| d.resize = ResizeState::Idle);
    }
    if !edges.intersects(ResizeEdge::TOP_LEFT) {
        return;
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
    state.space.map_element(window.clone(), loc, false);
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
