//! Operações nas janelas do modo float: posicionar, mover, redimensionar,
//! maximizar, minimizar e fechar.

use smithay::{
    desktop::Window,
    input::pointer::{Focus, GrabStartData},
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Point, Rectangle, Serial, Size},
};

use crate::frame::{deco_sizes, is_maximized, with_data};
use crate::grabs::{MoveGrab, ResizeEdge, ResizeGrab};
use crate::state::Olwm;

/// Posição do conteúdo de uma janela nova: no meio da área útil, com a barra de
/// título e a borda dentro da tela. Puro, para testar.
pub fn centered(
    area: Rectangle<i32, Logical>,
    size: Size<i32, Logical>,
    t: i32,
    b: i32,
) -> Point<i32, Logical> {
    let outer_w = size.w + 2 * b;
    let outer_h = size.h + t + 2 * b;
    let x = area.loc.x + ((area.size.w - outer_w) / 2).max(0) + b;
    let y = area.loc.y + ((area.size.h - outer_h) / 2).max(0) + t + b;
    Point::from((x, y))
}

/// Posição do conteúdo ao restaurar uma janela maximizada arrastada pela barra: o
/// mouse (`grab`) continua no mesmo ponto proporcional da largura e na mesma altura
/// da barra. `loc`/`size`: conteúdo maximizado; `restored`: tamanho de antes.
pub fn restored_grab_loc(
    loc: Point<i32, Logical>,
    size: Size<i32, Logical>,
    restored: Size<i32, Logical>,
    grab: Point<f64, Logical>,
    t: i32,
) -> Point<i32, Logical> {
    let frac = ((grab.x - loc.x as f64) / size.w.max(1) as f64).clamp(0.0, 1.0);
    let from_title_top = grab.y - (loc.y - t) as f64;
    Point::from((
        (grab.x - frac * restored.w as f64).round() as i32,
        (grab.y - from_title_top).round() as i32 + t,
    ))
}

impl Olwm {
    /// No primeiro quadro com tamanho, centraliza a janela nova.
    pub fn place_new_window(&mut self, w: &Window) {
        let size = w.geometry().size;
        if size.w <= 0 || size.h <= 0 || with_data(w, |d| d.placed) {
            return;
        }
        with_data(w, |d| d.placed = true);
        if is_maximized(w) {
            return;
        }
        let (t, b) = deco_sizes(w, &self.config.theme);
        let area = self.work_area_at(self.pointer_location);
        let loc = centered(area, size, t, b);
        self.space.map_element(w.clone(), loc, false);
    }

    pub fn start_move(&mut self, window: Window, start: GrabStartData<Olwm>, serial: Serial) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let Some(initial_loc) = self.space.element_location(&window) else {
            return;
        };
        let grab = MoveGrab {
            start_data: start,
            window,
            initial_loc,
            started: false,
        };
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }

    /// Começou a arrastar uma janela maximizada pela barra (o mouse estava em `grab`):
    /// restaura o tamanho e devolve a nova posição do conteúdo, com o mouse no mesmo
    /// ponto proporcional da barra.
    pub fn unmaximize_for_drag(
        &mut self,
        w: &Window,
        grab: Point<f64, Logical>,
    ) -> Option<Point<i32, Logical>> {
        if !is_maximized(w) {
            return None;
        }
        let restore = with_data(w, |d| d.restore)?;
        let loc = self.space.element_location(w)?;
        let (t, _) = deco_sizes(w, &self.config.theme);
        let new_loc = restored_grab_loc(loc, w.geometry().size, restore.size, grab, t);
        self.set_maximized(w, false, Some(new_loc));
        Some(new_loc)
    }

    pub fn start_resize(
        &mut self,
        window: Window,
        start: GrabStartData<Olwm>,
        edges: ResizeEdge,
        serial: Serial,
    ) {
        if is_maximized(&window) {
            return;
        }
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let Some(loc) = self.space.element_location(&window) else {
            return;
        };
        let initial = Rectangle::new(loc, window.geometry().size);
        let grab = ResizeGrab::start(start, window, edges, initial);
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }

    pub fn toggle_maximize(&mut self, w: &Window) {
        let max = !is_maximized(w);
        self.set_maximized(w, max, None);
    }

    /// Maximiza (ocupa a área útil, com a barra de título no topo) ou restaura.
    /// `restore_at`: onde pôr o conteúdo ao restaurar (padrão: onde estava antes).
    pub fn set_maximized(&mut self, w: &Window, maximize: bool, restore_at: Option<Point<i32, Logical>>) {
        let Some(toplevel) = w.toplevel().cloned() else {
            return;
        };
        let Some(loc) = self.space.element_location(w) else {
            return;
        };
        let theme = &self.config.theme;
        let t = if crate::frame::has_ssd(w) {
            theme.title_height
        } else {
            0
        };
        if maximize {
            let area = self.work_area_at(Point::from((loc.x as f64 + 1.0, loc.y as f64 + 1.0)));
            let current = Rectangle::new(loc, w.geometry().size);
            with_data(w, |d| d.restore = Some(current));
            toplevel.with_pending_state(|s| {
                s.states.set(xdg_toplevel::State::Maximized);
                s.size = Some((area.size.w, area.size.h - t).into());
            });
            self.space
                .map_element(w.clone(), (area.loc.x, area.loc.y + t), true);
        } else {
            let restore = with_data(w, |d| d.restore.take());
            toplevel.with_pending_state(|s| {
                s.states.unset(xdg_toplevel::State::Maximized);
                s.size = restore.map(|r| r.size);
            });
            if let Some(r) = restore {
                self.space
                    .map_element(w.clone(), restore_at.unwrap_or(r.loc), true);
            }
        }
        toplevel.send_pending_configure();
        self.dirty = true;
    }

    /// Tira da tela (volta pelo Alt+Tab; na etapa 6, pelo painel).
    pub fn minimize(&mut self, w: &Window) {
        let loc = self.space.element_location(w);
        with_data(w, |d| d.minimized_at = loc);
        self.space.unmap_elem(w);
        self.minimized.retain(|m| m != w);
        self.minimized.insert(0, w.clone());
        self.hover = None;
        self.pressed = None;
        self.focus_topmost();
    }

    pub fn unminimize(&mut self, w: &Window) {
        if let Some(i) = self.minimized.iter().position(|m| m == w) {
            self.minimized.remove(i);
            let loc = with_data(w, |d| d.minimized_at.take()).unwrap_or_else(|| {
                let area = self.work_area_at(self.pointer_location);
                let (t, b) = deco_sizes(w, &self.config.theme);
                centered(area, w.geometry().size, t, b)
            });
            self.space.map_element(w.clone(), loc, true);
        }
        self.focus_window(Some(w));
    }

    pub fn close(&mut self, w: &Window) {
        if let Some(t) = w.toplevel() {
            t.send_close();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restore_on_drag() {
        // Maximizada em (0, 30) 1280×770; antes era 400×300. Mouse no meio da barra.
        let p = restored_grab_loc(
            (0, 30).into(),
            (1280, 770).into(),
            (400, 300).into(),
            (640.0, 15.0).into(),
            30,
        );
        assert_eq!(p, Point::from((440, 30)));
        // Mouse perto do fechar: a janela restaurada fica com o fechar sob o mouse.
        let p = restored_grab_loc(
            (0, 30).into(),
            (1280, 770).into(),
            (400, 300).into(),
            (1270.0, 15.0).into(),
            30,
        );
        assert_eq!(p.x, 1270 - 397);
    }

    #[test]
    fn center() {
        let area = Rectangle::new((0, 0).into(), (1000, 800).into());
        // Conteúdo 400×300, barra 30, borda 1 → caixa 402×332.
        let p = centered(area, (400, 300).into(), 30, 1);
        assert_eq!(p, Point::from((300, 265)));
        // Maior que a tela: encosta no canto, com a barra visível.
        let p = centered(area, (2000, 2000).into(), 30, 1);
        assert_eq!(p, Point::from((1, 31)));
        // Segundo monitor à direita.
        let area = Rectangle::new((1000, 0).into(), (1000, 800).into());
        assert_eq!(centered(area, (400, 300).into(), 30, 1).x, 1300);
    }
}
