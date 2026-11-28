//! Operações nas janelas do modo float: posicionar, mover, redimensionar,
//! maximizar, minimizar e fechar.

use smithay::{
    desktop::Window,
    input::pointer::{Focus, GrabStartData},
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Point, Rectangle, Serial, Size},
};

use crate::decorations::{ResizeEdge, frame_sizes};
use crate::grabs::WindowGrab;
use crate::state::Clover;
use crate::window_data::{has_server_titlebar, is_maximized, with_data};

/// Posição do conteúdo de uma janela nova: no meio da área útil, com a barra de
/// título e a borda dentro da tela. `title`/`border`: medidas da moldura.
pub fn centered(
    area: Rectangle<i32, Logical>,
    size: Size<i32, Logical>,
    title: i32,
    border: i32,
) -> Point<i32, Logical> {
    let outer_w = size.w + 2 * border;
    let outer_h = size.h + title + 2 * border;
    // Se não couber, encosta no canto de cima à esquerda (a barra sempre visível).
    let free_x = (area.size.w - outer_w).max(0);
    let free_y = (area.size.h - outer_h).max(0);
    let x = area.loc.x + free_x / 2 + border;
    let y = area.loc.y + free_y / 2 + title + border;
    Point::from((x, y))
}

/// Posição do conteúdo ao restaurar uma janela maximizada arrastada pela barra: o
/// mouse (`grab`) continua no mesmo ponto proporcional da largura, e a barra na
/// mesma altura. `loc`/`size`: o conteúdo maximizado; `restored`: o tamanho de antes.
pub fn restored_grab_loc(
    loc: Point<i32, Logical>,
    size: Size<i32, Logical>,
    restored: Size<i32, Logical>,
    grab: Point<f64, Logical>,
) -> Point<i32, Logical> {
    let fraction = ((grab.x - loc.x as f64) / size.w.max(1) as f64).clamp(0.0, 1.0);
    let x = (grab.x - fraction * restored.w as f64).round() as i32;
    Point::from((x, loc.y))
}

impl Clover {
    /// No primeiro quadro com tamanho, centraliza a janela nova.
    pub fn place_new_window(&mut self, w: &Window) {
        let size = w.geometry().size;
        let already_placed = with_data(w, |d| d.placed);
        if size.w <= 0 || size.h <= 0 || already_placed {
            return;
        }
        with_data(w, |d| d.placed = true);
        if is_maximized(w) || crate::window_data::is_fullscreen(w) {
            return;
        }
        let s = frame_sizes(w, &self.config.theme);
        let area = self.work_area_at(self.pointer_location);
        self.space
            .map_element(w.clone(), centered(area, size, s.title, s.border), false);
    }

    /// Começa a mover a janela com o mouse (o botão já está apertado).
    pub fn start_move(&mut self, window: Window, start: GrabStartData<Clover>, serial: Serial) {
        let Some(pointer) = self.seat.get_pointer() else {
            return;
        };
        let Some(initial_loc) = self.space.element_location(&window) else {
            return;
        };
        let grab = WindowGrab::moving(start, window, initial_loc);
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }

    /// Começa a redimensionar pelos lados `edges`.
    pub fn start_resize(
        &mut self,
        window: Window,
        start: GrabStartData<Clover>,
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
        let grab = WindowGrab::resizing(start, window, edges, initial);
        pointer.set_grab(self, grab, serial, Focus::Clear);
    }

    /// Começou a arrastar uma janela maximizada ou encaixada (o mouse estava em
    /// `grab`): ela volta ao tamanho de antes. Devolve a nova posição do conteúdo.
    pub fn restore_for_drag(&mut self, w: &Window, grab: Point<f64, Logical>) -> Option<Point<i32, Logical>> {
        let loc = self.space.element_location(w)?;
        let size = w.geometry().size;
        if is_maximized(w) {
            let restore = with_data(w, |d| d.restore)?;
            let new_loc = restored_grab_loc(loc, size, restore.size, grab);
            self.set_maximized(w, false, Some(new_loc));
            return Some(new_loc);
        }
        let before = with_data(w, |d| d.snapped.and(d.snap_restore))?;
        let new_loc = restored_grab_loc(loc, size, before.size, grab);
        self.unsnap_window(w, Some(new_loc));
        Some(new_loc)
    }

    pub fn toggle_maximize(&mut self, w: &Window) {
        let maximize = !is_maximized(w);
        self.set_maximized(w, maximize, None);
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
        let title = if has_server_titlebar(w) {
            self.config.theme.title_height
        } else {
            0
        };
        if maximize {
            let area = self.work_area_at(Point::from((loc.x as f64 + 1.0, loc.y as f64 + 1.0)));
            // Encaixada (Aero Snap): o "de antes" é o tamanho antes do encaixe.
            let before_snap = with_data(w, |d| {
                d.snapped = None;
                d.snap_restore.take()
            });
            let current = before_snap.unwrap_or(Rectangle::new(loc, w.geometry().size));
            // Guarda onde estava só na primeira vez (dois pedidos seguidos não perdem
            // a posição de antes).
            with_data(w, |d| {
                if d.restore.is_none() {
                    d.restore = Some(current);
                }
            });
            toplevel.with_pending_state(|s| {
                s.states.set(xdg_toplevel::State::Maximized);
                s.size = Some((area.size.w, area.size.h - title).into());
            });
            self.space
                .map_element(w.clone(), (area.loc.x, area.loc.y + title), true);
        } else {
            let restore = with_data(w, |d| d.restore.take());
            // Sem tamanho de antes (abriu já maximizada): o app escolhe o tamanho e a
            // janela é centralizada no próximo quadro.
            let restore = restore.filter(|r| r.size.w > 0 && r.size.h > 0);
            toplevel.with_pending_state(|s| {
                s.states.unset(xdg_toplevel::State::Maximized);
                s.size = restore.map(|r| r.size);
            });
            match restore {
                Some(r) => self
                    .space
                    .map_element(w.clone(), restore_at.unwrap_or(r.loc), true),
                None => with_data(w, |d| d.placed = false),
            }
        }
        toplevel.send_pending_configure();
        self.dirty = true;
    }

    /// Tela cheia: a janela cobre o monitor inteiro (também o painel), sem moldura.
    /// Vale nos dois modos; ao sair, volta para onde estava (ou para o arranjo do tiling).
    pub fn set_fullscreen(&mut self, w: &Window, on: bool) {
        let Some(toplevel) = w.toplevel().cloned() else {
            return;
        };
        let Some(loc) = self.space.element_location(w) else {
            return;
        };
        if on {
            let center = Point::from((loc.x as f64 + 1.0, loc.y as f64 + 1.0));
            let output = self
                .space
                .output_under(center)
                .next()
                .or_else(|| self.space.outputs().next())
                .cloned();
            let Some(screen) = output.and_then(|o| self.space.output_geometry(&o)) else {
                return;
            };
            let current = Rectangle::new(loc, w.geometry().size);
            with_data(w, |d| {
                if d.fullscreen_restore.is_none() {
                    d.fullscreen_restore = Some(current);
                }
            });
            toplevel.with_pending_state(|s| {
                s.states.set(xdg_toplevel::State::Fullscreen);
                s.size = Some(screen.size);
            });
            self.space.map_element(w.clone(), screen.loc, true);
        } else {
            let restore = with_data(w, |d| d.fullscreen_restore.take());
            toplevel.with_pending_state(|s| {
                s.states.unset(xdg_toplevel::State::Fullscreen);
                s.size = restore.map(|r| r.size);
            });
            if let Some(r) = restore {
                self.space.map_element(w.clone(), r.loc, true);
            }
        }
        if toplevel.is_initial_configure_sent() {
            toplevel.send_pending_configure();
        }
        // No tiling, as outras janelas (e esta, ao sair) voltam ao arranjo.
        self.arrange();
        self.dirty = true;
    }

    /// Tira da tela (volta pelo `Alt+Tab` e pelo painel).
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

    /// Volta uma janela minimizada para onde estava.
    pub fn unminimize(&mut self, w: &Window) {
        let Some(index) = self.minimized.iter().position(|m| m == w) else {
            self.focus_window(Some(w));
            return;
        };
        self.minimized.remove(index);
        let loc = match with_data(w, |d| d.minimized_at.take()) {
            Some(loc) => loc,
            None => {
                let area = self.work_area_at(self.pointer_location);
                let s = frame_sizes(w, &self.config.theme);
                centered(area, w.geometry().size, s.title, s.border)
            }
        };
        self.space.map_element(w.clone(), loc, true);
        self.focus_window(Some(w));
    }

    /// Pede ao app para fechar (ele pode perguntar "salvar?" antes).
    pub fn close(&mut self, w: &Window) {
        if let Some(toplevel) = w.toplevel() {
            toplevel.send_close();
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
        );
        assert_eq!(p, Point::from((440, 30)));
        // Mouse perto do fechar: a janela restaurada fica com o fechar sob o mouse.
        let p = restored_grab_loc(
            (0, 30).into(),
            (1280, 770).into(),
            (400, 300).into(),
            (1270.0, 15.0).into(),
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
