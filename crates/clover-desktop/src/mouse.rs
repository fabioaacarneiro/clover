//! O mouse na área de trabalho: clique e duplo clique nos ícones, o retângulo de
//! seleção a partir do vazio, o menu do botão direito e o começo do arrastar.
//!
//! O arrastar usa o arrastar e soltar do Wayland desde o começo (e não só ao sair da
//! janela, como no gerenciador de arquivos): a área de trabalho cobre o monitor
//! inteiro, então só o compositor sabe se o mouse está em cima de uma janela. Soltar
//! na própria área de trabalho chega como "arquivos soltos" (`receive_files`).

use std::time::{Duration, Instant};

use clover_ui::{MouseButton, Rect, Ui};

use crate::app::{Desktop, Drag, MenuTarget, Press, Rubber};
use crate::menus;
use crate::selection::{apply_rect, drag_rect, grid_order, rect_hits};

/// Quanto o mouse anda (pontos) com o botão apertado para virar um arrastar.
const DRAG_THRESHOLD: f32 = 5.0;
/// Dois cliques no mesmo ícone dentro deste tempo abrem.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// A parte da célula que recebe o clique (a célula, sem a folga da borda).
pub fn hit_rect(cell: Rect) -> Rect {
    Rect::new(cell.x + 2.0, cell.y + 2.0, cell.w - 4.0, cell.h - 4.0)
}

/// O ícone embaixo do ponto.
pub fn icon_at(places: &[(String, Rect)], point: (f32, f32)) -> Option<String> {
    let found = places.iter().find(|(_, rect)| hit_rect(*rect).contains(point));
    found.map(|(key, _)| key.clone())
}

impl Desktop {
    pub fn mouse(&mut self, ui: &mut Ui, places: &[(String, Rect)]) {
        let Some(pointer) = ui.pointer() else {
            return;
        };
        if ui.input().pressed {
            self.left_press(ui, places, pointer);
        }
        if ui.input().button_down {
            self.left_held(ui, places, pointer);
        }
        if ui.input().released {
            self.left_release();
        }
        let right_pressed = ui
            .input()
            .buttons
            .iter()
            .any(|b| b.button == MouseButton::Right && b.pressed);
        if right_pressed {
            self.right_press(ui, places, pointer);
        }
    }

    /// Apertou o botão esquerdo: num ícone escolhe (e pode virar arrastar ou duplo
    /// clique); no vazio começa o retângulo.
    fn left_press(&mut self, ui: &mut Ui, places: &[(String, Rect)], pointer: (f32, f32)) {
        self.drag = None;
        if self.rename.is_some() {
            // Clicou fora do campo: vale o nome digitado.
            self.finish_rename();
        }
        let (ctrl, shift) = (ui.input().ctrl, ui.input().shift);
        let Some(key) = icon_at(places, pointer) else {
            if !ctrl {
                self.selection.clear();
            }
            self.rubber = Some(Rubber {
                start: pointer,
                before: self.selection.clone(),
            });
            return;
        };
        if self.is_double_click(&key) {
            self.selection.set(&key);
            self.open_selected();
            return;
        }
        let was_selected = self.selection.contains(&key);
        // Um ícone já escolhido sem Ctrl/Shift: espera soltar (pode ser o começo de
        // arrastar vários).
        if !(was_selected && !ctrl && !shift) {
            let order = grid_order(places);
            self.selection.click(&order, &key, ctrl, shift);
        }
        self.press = Some(Press {
            key,
            at: pointer,
            was_selected,
        });
    }

    /// O segundo clique rápido no mesmo ícone.
    fn is_double_click(&mut self, key: &str) -> bool {
        let now = Instant::now();
        let double =
            matches!(&self.last_click, Some((last, when)) if last == key && now - *when < DOUBLE_CLICK);
        // Depois de um duplo clique, a contagem começa de novo.
        self.last_click = if double {
            None
        } else {
            Some((key.to_string(), now))
        };
        double
    }

    /// Com o botão apertado: o retângulo acompanha o mouse; num ícone, andar um pouco
    /// começa o arrastar.
    fn left_held(&mut self, ui: &mut Ui, places: &[(String, Rect)], pointer: (f32, f32)) {
        if let Some(rubber) = &self.rubber {
            let rect = drag_rect(rubber.start, pointer);
            let hits = rect_hits(rect, places);
            let mut selection = rubber.before.clone();
            apply_rect(&mut selection, &hits, true);
            self.selection = selection;
            ui.request_repaint();
            return;
        }
        let Some(press) = &self.press else {
            return;
        };
        let moved = (pointer.0 - press.at.0).abs().max((pointer.1 - press.at.1).abs());
        if moved <= DRAG_THRESHOLD {
            return;
        }
        let start = press.at;
        self.press = None;
        let dragged: Vec<_> = self
            .selected_items()
            .into_iter()
            .filter(|i| !i.is_trash())
            .collect();
        if dragged.is_empty() {
            return;
        }
        let paths: Vec<_> = dragged.iter().map(|i| i.path.clone()).collect();
        ui.start_drag_files(paths.clone());
        self.drag = Some(Drag {
            keys: dragged.into_iter().map(|i| i.key).collect(),
            paths,
            start,
        });
    }

    /// Soltou sem arrastar: num ícone que já estava escolhido, fica só ele.
    fn left_release(&mut self) {
        self.rubber = None;
        if let Some(press) = self.press.take()
            && press.was_selected
        {
            self.selection.set(&press.key);
        }
    }

    /// Botão direito: num ícone, o menu dele (escolhendo-o, se não estava); no vazio,
    /// o menu da área de trabalho.
    fn right_press(&mut self, ui: &mut Ui, places: &[(String, Rect)], pointer: (f32, f32)) {
        if self.rename.is_some() {
            self.finish_rename();
        }
        let at = ui.pointer_in_window().unwrap_or(pointer);
        self.menu_at = at;
        let Some(key) = icon_at(places, pointer) else {
            self.selection.clear();
            self.menu_target = MenuTarget::Empty;
            let state = self.menu_state();
            self.menu.open_at(at.0, at.1, menus::desktop_menu(&state));
            return;
        };
        if !self.selection.contains(&key) {
            self.selection.set(&key);
        }
        self.menu_target = MenuTarget::Items;
        let trash = self.item(&key).filter(|i| i.is_trash()).cloned();
        let items = match trash {
            Some(trash) => menus::trash_menu(matches!(trash.kind, crate::items::Kind::Trash { full: true })),
            None => menus::item_menu(),
        };
        self.menu.open_at(at.0, at.1, items);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icone_embaixo_do_ponto() {
        let places = vec![
            ("a".to_string(), Rect::new(0.0, 0.0, 76.0, 100.0)),
            ("b".to_string(), Rect::new(0.0, 100.0, 76.0, 100.0)),
        ];
        assert_eq!(icon_at(&places, (30.0, 150.0)), Some("b".into()));
        assert_eq!(icon_at(&places, (75.0, 50.0)), None, "a folga da borda não conta");
        assert_eq!(icon_at(&places, (200.0, 50.0)), None);
    }
}
