//! `Alt+Tab` com a lista na tela (Windows 10 com os efeitos desligados).
//!
//! Enquanto o `Alt` está apertado, cada `Tab` escolhe a próxima janela (com `Shift`,
//! a anterior) e a lista mostra a escolhida. Soltar o `Alt` troca; `Esc` cancela.
//! Sem modificador apertado (atalho sem `Alt`, ou um teste), a troca é na hora.

use clover_draw::Pixmap;
use clover_draw::switcher::{ICON, SwitchItem, box_size, render_switcher};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    desktop::Window,
    utils::{Logical, Point},
};

use crate::render::CloverElement;
use crate::state::Clover;
use crate::window_data::with_data;
use crate::window_data::{app_id_of, title_of};

/// A lista aberta.
pub struct Switcher {
    windows: Vec<Window>,
    selected: usize,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

/// O próximo índice (ou o anterior), dando a volta.
pub fn step(index: usize, len: usize, forward: bool) -> usize {
    if len == 0 {
        return 0;
    }
    if forward {
        (index + 1) % len
    } else {
        (index + len - 1) % len
    }
}

impl Clover {
    /// As janelas na ordem do `Alt+Tab`: da de cima para a de baixo, minimizadas no fim.
    /// Só as da área de trabalho atual (como no Windows): uma minimizada de outra área
    /// voltaria na tela errada.
    fn switch_order(&self) -> Vec<Window> {
        let mut order: Vec<Window> = self.space.elements().rev().cloned().collect();
        for w in &self.minimized {
            if with_data(w, |d| d.workspace) == self.active_workspace {
                order.push(w.clone());
            }
        }
        order
    }

    /// Algum modificador está apertado (o `Alt` do `Alt+Tab`).
    fn switch_modifier_held(&self) -> bool {
        let held = self
            .seat
            .get_keyboard()
            .map(|k| k.modifier_state())
            .unwrap_or_default();
        self.debug_modifier_held || held.alt || held.ctrl || held.logo
    }

    /// `switch_window next/prev`.
    pub fn switch_window(&mut self, forward: bool) {
        let order = self.switch_order();
        if order.is_empty() {
            return;
        }
        let current = self
            .focused_window()
            .and_then(|f| order.iter().position(|w| *w == f));
        if !self.switch_modifier_held() {
            // Troca na hora (sem lista).
            let target = match current {
                Some(i) => step(i, order.len(), forward),
                None => 0,
            };
            self.bring_to_front(&order[target].clone());
            return;
        }
        match self.switcher.as_mut() {
            Some(s) => s.selected = step(s.selected, s.windows.len(), forward),
            None => {
                let start = current.unwrap_or(0);
                let selected = if current.is_some() {
                    step(start, order.len(), forward)
                } else {
                    0
                };
                self.switcher = Some(Switcher {
                    windows: order,
                    selected,
                    drawn: None,
                });
            }
        }
        self.dirty = true;
    }

    /// Soltou o `Alt`: vai para a janela escolhida.
    pub fn finish_switch(&mut self) {
        let Some(s) = self.switcher.take() else { return };
        if let Some(w) = s.windows.get(s.selected).cloned() {
            self.bring_to_front(&w);
        }
        self.dirty = true;
    }

    pub fn cancel_switch(&mut self) {
        self.switcher = None;
        self.dirty = true;
    }

    fn bring_to_front(&mut self, w: &Window) {
        if self.minimized.contains(w) {
            self.unminimize(w);
        } else {
            self.focus_window(Some(w));
        }
    }

    /// A lista no meio da tela (área útil do monitor do mouse).
    pub fn switcher_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let Some(s) = self.switcher.as_ref() else { return };
        let windows = s.windows.clone();
        let selected = s.selected;
        let titles: Vec<String> = windows.iter().map(title_of).collect();
        let key = format!(
            "{scale}|{selected}|{}|{}",
            titles.join("\u{1}"),
            self.theme_generation
        );
        let fresh = matches!(&s.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let icon_px = (ICON as f64 * scale).round() as u32;
            let icons: Vec<Option<Pixmap>> = windows
                .iter()
                .map(|w| self.task_icon(&app_id_of(w), icon_px))
                .collect();
            let items: Vec<SwitchItem> = titles
                .iter()
                .zip(&icons)
                .map(|(title, icon)| SwitchItem {
                    icon: icon.as_ref(),
                    title,
                })
                .collect();
            let pm = render_switcher(&mut self.text, &self.config.theme, scale, &items, selected);
            if let Some(s) = self.switcher.as_mut() {
                s.drawn = Some((key, pm));
            }
        }
        let area = self.work_area_at(self.pointer_location);
        let Some(s) = self.switcher.as_ref() else { return };
        let Some((_, list)) = &s.drawn else {
            return;
        };
        let (w, h) = box_size(s.windows.len());
        let loc = Point::<i32, Logical>::from((
            area.loc.x + (area.size.w - w) / 2,
            area.loc.y + (area.size.h - h) / 2,
        ));
        let list = list.clone();
        self.piece_elements(renderer, "switcher", &list, loc, scale, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stepping() {
        assert_eq!(step(0, 3, true), 1);
        assert_eq!(step(2, 3, true), 0);
        assert_eq!(step(0, 3, false), 2);
        assert_eq!(step(0, 0, true), 0);
    }
}
