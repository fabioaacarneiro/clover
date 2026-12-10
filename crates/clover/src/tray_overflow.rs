//! A seta "^" da bandeja (Windows 10): os ícones dos apps que não estão fixados em
//! `panel.tray_pinned` ficam escondidos numa caixinha que abre acima da seta.
//!
//! Na caixinha os ícones respondem como no painel (`tray_clicked`): o clique esquerdo
//! ativa (e fecha a caixinha), o direito abre o menu do app acima dela e o do meio
//! faz a ação secundária. Com `panel.tray_overflow = false` não há seta: todos os
//! ícones ficam no painel, como antes.

use clover_draw::Pixmap;
use clover_draw::panel::tray_box::{cell_at, render, size};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use crate::panel::Slot;
use crate::popups::Popup;
use crate::render::CloverElement;
use crate::state::Clover;

pub struct TrayOverflow {
    pub area: Rectangle<i32, Logical>,
    hover: Option<usize>,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

/// Separa os ícones da bandeja (pelos ids, na ordem em que os apps apareceram) em
/// fixados no painel e escondidos atrás da seta. Devolve os índices de cada grupo.
pub fn pinned_and_hidden(ids: &[String], pinned: &[String], overflow: bool) -> (Vec<usize>, Vec<usize>) {
    let mut on_panel = Vec::new();
    let mut hidden = Vec::new();
    for (i, id) in ids.iter().enumerate() {
        if !overflow || pinned.contains(id) {
            on_panel.push(i);
        } else {
            hidden.push(i);
        }
    }
    (on_panel, hidden)
}

impl Clover {
    /// Os índices (em `tray.items`) dos ícones fixados e dos escondidos.
    fn tray_groups(&self) -> (Vec<usize>, Vec<usize>) {
        let ids: Vec<String> = self.tray.items.iter().map(|item| item.id.clone()).collect();
        let panel = &self.config.panel;
        pinned_and_hidden(&ids, &panel.tray_pinned, panel.tray_overflow)
    }

    /// O que o item `tray` do painel mostra: a seta (só com ícone escondido) e os
    /// ícones fixados.
    pub fn tray_slots(&self) -> Vec<Slot> {
        let (on_panel, hidden) = self.tray_groups();
        let mut slots = Vec::new();
        if !hidden.is_empty() {
            slots.push(Slot::TrayOverflow);
        }
        for i in on_panel {
            slots.push(Slot::Tray(i));
        }
        slots
    }

    /// Abre a caixinha acima da seta (o clique na seta já fechou o que estava aberto).
    pub fn open_tray_overflow(&mut self) {
        let (_, hidden) = self.tray_groups();
        if hidden.is_empty() {
            return;
        }
        self.close_popups();
        let (w, h) = size(hidden.len());
        // Centrada na seta (o ponto do clique), sem passar da borda do monitor.
        let anchor = Point::from((self.pointer_location.x - w as f64 / 2.0, self.pointer_location.y));
        let area = self.panel_menu_area(anchor, w, h);
        self.popup = Some(Popup::TrayOverflow(TrayOverflow {
            area,
            hover: None,
            drawn: None,
        }));
        self.dirty = true;
    }

    /// A caixinha, se for ela o painel aberto.
    pub fn tray_overflow_area(&self) -> Option<Rectangle<i32, Logical>> {
        match &self.popup {
            Some(Popup::TrayOverflow(overflow)) => Some(overflow.area),
            _ => None,
        }
    }

    /// O ícone escondido em `p` (o índice em `tray.items`).
    fn tray_overflow_item_at(&self, p: Point<f64, Logical>) -> Option<usize> {
        let area = self.tray_overflow_area()?;
        let (_, hidden) = self.tray_groups();
        let x = (p.x - area.loc.x as f64) as i32;
        let y = (p.y - area.loc.y as f64) as i32;
        let cell = cell_at(hidden.len(), x, y)?;
        hidden.get(cell).copied()
    }

    pub fn tray_overflow_motion(&mut self, p: Point<f64, Logical>) {
        let item = self.tray_overflow_item_at(p);
        let (_, hidden) = self.tray_groups();
        let cell = item.and_then(|i| hidden.iter().position(|h| *h == i));
        if let Some(Popup::TrayOverflow(overflow)) = self.popup.as_mut()
            && overflow.hover != cell
        {
            overflow.hover = cell;
            self.dirty = true;
        }
    }

    pub fn tray_overflow_press(&mut self, p: Point<f64, Logical>, button: u32) {
        let Some(item) = self.tray_overflow_item_at(p) else {
            return;
        };
        self.tray_clicked(item, button);
        // O clique esquerdo ativa o app e fecha a caixinha (se ele não pediu um menu).
        if button == crate::input::BTN_LEFT && self.tray.pending_menu.is_none() {
            self.close_popups();
        }
    }

    pub fn tray_overflow_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let (_, hidden) = self.tray_groups();
        let Some(Popup::TrayOverflow(overflow)) = &self.popup else {
            return;
        };
        let key = format!(
            "{scale}|{hidden:?}|{:?}|{}|{}",
            overflow.hover, self.tray.generation, self.theme_generation
        );
        let fresh = matches!(&overflow.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let px = (clover_draw::panel::TRAY_ICON as f64 * scale).round() as u32;
            let items: Vec<_> = hidden
                .iter()
                .filter_map(|i| self.tray.items.get(*i).cloned())
                .collect();
            let images: Vec<Option<Pixmap>> = items.iter().map(|item| self.tray_icon(item, px)).collect();
            let icons: Vec<(Option<&Pixmap>, &str)> = images
                .iter()
                .zip(&items)
                .map(|(image, item)| (image.as_ref(), item.title.as_str()))
                .collect();
            let hover = match &self.popup {
                Some(Popup::TrayOverflow(overflow)) => overflow.hover,
                _ => None,
            };
            let list = render(&mut self.text, &self.config.theme, scale, &icons, hover);
            if let Some(Popup::TrayOverflow(overflow)) = self.popup.as_mut() {
                overflow.drawn = Some((key, list));
            }
        }
        let Some(Popup::TrayOverflow(overflow)) = &self.popup else {
            return;
        };
        let Some((_, list)) = &overflow.drawn else {
            return;
        };
        let (loc, list) = (overflow.area.loc, list.clone());
        self.piece_elements(renderer, "tray overflow", &list, loc, scale, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn pinned_stay_on_the_panel() {
        let all = ids(&["nm-applet", "discord", "steam"]);
        let (on_panel, hidden) = pinned_and_hidden(&all, &ids(&["discord"]), true);
        assert_eq!(on_panel, vec![1]);
        assert_eq!(hidden, vec![0, 2]);
    }

    #[test]
    fn without_overflow_everything_is_on_the_panel() {
        let all = ids(&["nm-applet", "discord"]);
        let (on_panel, hidden) = pinned_and_hidden(&all, &[], false);
        assert_eq!(on_panel, vec![0, 1]);
        assert!(hidden.is_empty());
    }
}
