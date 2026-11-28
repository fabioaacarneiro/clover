//! Aero Snap sem efeitos (Windows 10 com "melhor desempenho"): arrastar uma janela
//! até a borda da tela encaixa ela na metade, num quarto (cantos) ou maximiza (topo).
//! Enquanto arrasta, um contorno azul mostra onde ela vai ficar (sem transparência).
//! `Super+←` e `Super+→` fazem o mesmo pelo teclado.

use smithay::{
    desktop::Window,
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Point, Rectangle},
};

use crate::decorations::{FrameSizes, frame_sizes};
use crate::state::Clover;
use crate::window_data::{is_maximized, with_data};

/// Distância da borda (pontos) que conta como "encostou".
const EDGE: f64 = 2.0;
/// Perto de um canto (pontos ao longo da borda), o encaixe é num quarto.
const CORNER: f64 = 48.0;

/// Onde a janela encaixa.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapZone {
    Left,
    Right,
    /// Topo: maximiza.
    Top,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// A zona de encaixe com o mouse em `p` numa área útil `area` (ou nenhuma).
pub fn zone_at(p: Point<f64, Logical>, area: Rectangle<i32, Logical>) -> Option<SnapZone> {
    let left = p.x <= area.loc.x as f64 + EDGE;
    let right = p.x >= (area.loc.x + area.size.w) as f64 - 1.0 - EDGE;
    let top = p.y <= area.loc.y as f64 + EDGE;
    let near_top = p.y <= area.loc.y as f64 + CORNER;
    let near_bottom = p.y >= (area.loc.y + area.size.h) as f64 - CORNER;
    let near_left = p.x <= area.loc.x as f64 + CORNER;
    let near_right = p.x >= (area.loc.x + area.size.w) as f64 - CORNER;
    match (left, right, top) {
        (true, _, _) if near_top => Some(SnapZone::TopLeft),
        (true, _, _) if near_bottom => Some(SnapZone::BottomLeft),
        (true, _, _) => Some(SnapZone::Left),
        (_, true, _) if near_top => Some(SnapZone::TopRight),
        (_, true, _) if near_bottom => Some(SnapZone::BottomRight),
        (_, true, _) => Some(SnapZone::Right),
        (_, _, true) if near_left => Some(SnapZone::TopLeft),
        (_, _, true) if near_right => Some(SnapZone::TopRight),
        (_, _, true) => Some(SnapZone::Top),
        _ => None,
    }
}

/// O retângulo de fora (moldura inteira) de uma zona na área útil.
pub fn zone_rect(zone: SnapZone, area: Rectangle<i32, Logical>) -> Rectangle<i32, Logical> {
    let (x, y, w, h) = (area.loc.x, area.loc.y, area.size.w, area.size.h);
    let (half_w, half_h) = (w / 2, h / 2);
    let (x, y, w, h) = match zone {
        SnapZone::Top => (x, y, w, h),
        SnapZone::Left => (x, y, half_w, h),
        SnapZone::Right => (x + half_w, y, w - half_w, h),
        SnapZone::TopLeft => (x, y, half_w, half_h),
        SnapZone::TopRight => (x + half_w, y, w - half_w, half_h),
        SnapZone::BottomLeft => (x, y + half_h, half_w, h - half_h),
        SnapZone::BottomRight => (x + half_w, y + half_h, w - half_w, h - half_h),
    };
    Rectangle::new((x, y).into(), (w, h).into())
}

/// O conteúdo (sem barra e borda) que cabe num retângulo de fora.
pub fn content_in(outer: Rectangle<i32, Logical>, s: FrameSizes) -> Rectangle<i32, Logical> {
    let b = s.border;
    Rectangle::new(
        (outer.loc.x + b, outer.loc.y + s.title + b).into(),
        (outer.size.w - 2 * b, outer.size.h - s.title - 2 * b).into(),
    )
}

impl Clover {
    /// Encaixa a janela numa zona (o topo maximiza). Guarda o tamanho de antes para
    /// voltar ao arrastar ou com `Super+↓`.
    pub fn snap_window(&mut self, w: &Window, zone: SnapZone, before: Rectangle<i32, Logical>) {
        if zone == SnapZone::Top {
            with_data(w, |d| d.restore = Some(before));
            self.set_maximized(w, true, None);
            return;
        }
        let Some(toplevel) = w.toplevel().cloned() else {
            return;
        };
        let Some(loc) = self.space.element_location(w) else {
            return;
        };
        if is_maximized(w) {
            self.set_maximized(w, false, None);
        }
        let area = self.work_area_at(Point::from((loc.x as f64 + 1.0, loc.y as f64 + 1.0)));
        let content = content_in(zone_rect(zone, area), frame_sizes(w, &self.config.theme));
        with_data(w, |d| {
            d.snapped = Some(zone);
            if d.snap_restore.is_none() {
                d.snap_restore = Some(before);
            }
        });
        toplevel.with_pending_state(|s| {
            s.size = Some(content.size);
            s.states.set(xdg_toplevel::State::TiledLeft);
            s.states.set(xdg_toplevel::State::TiledRight);
            s.states.set(xdg_toplevel::State::TiledTop);
            s.states.set(xdg_toplevel::State::TiledBottom);
        });
        toplevel.send_pending_configure();
        self.space.map_element(w.clone(), content.loc, true);
        self.dirty = true;
    }

    /// Tira do encaixe: volta ao tamanho de antes. `at`: onde pôr o conteúdo (padrão:
    /// onde estava antes). Devolve se a janela estava encaixada.
    pub fn unsnap_window(&mut self, w: &Window, at: Option<Point<i32, Logical>>) -> bool {
        let Some(before) = with_data(w, |d| d.snapped.take().and(d.snap_restore.take())) else {
            return false;
        };
        if let Some(toplevel) = w.toplevel() {
            toplevel.with_pending_state(|s| {
                s.size = Some(before.size);
                s.states.unset(xdg_toplevel::State::TiledLeft);
                s.states.unset(xdg_toplevel::State::TiledRight);
                s.states.unset(xdg_toplevel::State::TiledTop);
                s.states.unset(xdg_toplevel::State::TiledBottom);
            });
            toplevel.send_pending_configure();
        }
        self.space.map_element(w.clone(), at.unwrap_or(before.loc), true);
        self.dirty = true;
        true
    }

    /// `Super+←`/`Super+→`: encaixa na metade; do outro lado, volta ao normal.
    pub fn snap_by_key(&mut self, w: &Window, zone: SnapZone) {
        let current = with_data(w, |d| d.snapped);
        let opposite = matches!(
            (current, zone),
            (Some(SnapZone::Left), SnapZone::Right) | (Some(SnapZone::Right), SnapZone::Left)
        );
        if opposite {
            self.unsnap_window(w, None);
            return;
        }
        let Some(loc) = self.space.element_location(w) else {
            return;
        };
        let before = Rectangle::new(loc, w.geometry().size);
        self.snap_window(w, zone, before);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area() -> Rectangle<i32, Logical> {
        Rectangle::new((0, 0).into(), (1280, 760).into())
    }

    fn p(x: f64, y: f64) -> Point<f64, Logical> {
        Point::from((x, y))
    }

    #[test]
    fn zones() {
        assert_eq!(zone_at(p(0.0, 400.0), area()), Some(SnapZone::Left));
        assert_eq!(zone_at(p(1279.0, 400.0), area()), Some(SnapZone::Right));
        assert_eq!(zone_at(p(640.0, 0.0), area()), Some(SnapZone::Top));
        assert_eq!(zone_at(p(0.0, 10.0), area()), Some(SnapZone::TopLeft));
        assert_eq!(zone_at(p(10.0, 0.0), area()), Some(SnapZone::TopLeft));
        assert_eq!(zone_at(p(1279.0, 750.0), area()), Some(SnapZone::BottomRight));
        assert_eq!(zone_at(p(0.0, 750.0), area()), Some(SnapZone::BottomLeft));
        assert_eq!(zone_at(p(640.0, 400.0), area()), None);
        assert_eq!(zone_at(p(5.0, 400.0), area()), None);
    }

    #[test]
    fn rects() {
        assert_eq!(
            zone_rect(SnapZone::Left, area()),
            Rectangle::new((0, 0).into(), (640, 760).into())
        );
        assert_eq!(
            zone_rect(SnapZone::Right, area()),
            Rectangle::new((640, 0).into(), (640, 760).into())
        );
        assert_eq!(
            zone_rect(SnapZone::BottomRight, area()),
            Rectangle::new((640, 380).into(), (640, 380).into())
        );
        let s = FrameSizes {
            title: 30,
            border: 1,
            margin: 6,
        };
        let content = content_in(zone_rect(SnapZone::Left, area()), s);
        assert_eq!(content, Rectangle::new((1, 31).into(), (638, 728).into()));
    }
}
