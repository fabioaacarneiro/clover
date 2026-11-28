//! A barra de abas, em cima da lista (como no Explorer++): uma aba por lugar, com o
//! ícone e o nome. Clicar troca de aba; o "×" ou o botão do meio fecham; o "+" e o
//! duplo clique no espaço vazio abrem uma aba nova.

use clover_ui::{MouseButton, Rect, Ui};

use crate::app::Explorer;
use crate::commands::Action;
use crate::item_icons::draw_place_icon;
use crate::style::{BAR_BG, DIM_TEXT, HEADER_LINE, HOVER, PANE_BG, SMALL_ICON, TAB_BAR_H, TEXT, TEXT_COLOR};

/// Largura máxima e mínima de uma aba, e a do botão de fechar dentro dela.
const TAB_MAX_W: f32 = 200.0;
const TAB_MIN_W: f32 = 90.0;
const CLOSE_W: f32 = 20.0;

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let bar = ui.allocate_tight(0.0, TAB_BAR_H);
    ui.fill(bar, BAR_BG);
    let count = explorer.tabs.len();
    // As abas dividem a largura (sobrando o lugar do "+"), entre o mínimo e o máximo.
    let room = bar.w - TAB_BAR_H - 8.0;
    let tab_w = (room / count as f32).clamp(TAB_MIN_W, TAB_MAX_W);
    let mut x = bar.x + 4.0;
    for index in 0..count {
        let rect = Rect::new(x, bar.y + 3.0, tab_w, TAB_BAR_H - 3.0);
        x += tab_w + 2.0;
        draw_tab(explorer, ui, index, rect);
    }
    // O "+" de aba nova.
    let plus = Rect::new(x + 2.0, bar.y + 3.0, TAB_BAR_H - 3.0, TAB_BAR_H - 3.0);
    let id = ui.next_id("new-tab");
    let resp = ui.interact(id, plus);
    if resp.hovered {
        ui.fill(plus, HOVER);
    }
    ui.draw_text_in("+", plus, plus.x + 8.0, 16.0, DIM_TEXT);
    if resp.clicked {
        explorer.actions.push(Action::Command("file.new_tab".into()));
    }
    // Duplo clique no espaço vazio da barra também abre uma aba.
    let empty = Rect::new(
        plus.x + plus.w,
        bar.y,
        (bar.x + bar.w - plus.x - plus.w).max(0.0),
        bar.h,
    );
    let id = ui.next_id("tab-bar-empty");
    if ui.interact(id, empty).double_clicked {
        explorer.actions.push(Action::Command("file.new_tab".into()));
    }
    // A linha embaixo das abas (a aba aberta "se abre" para a lista: sem linha nela).
    ui.fill(Rect::new(bar.x, bar.y + bar.h - 1.0, bar.w, 1.0), HEADER_LINE);
    let active = active_rect(explorer.active, bar, tab_w);
    ui.fill(
        Rect::new(active.x + 1.0, bar.y + bar.h - 1.0, active.w - 2.0, 1.0),
        PANE_BG,
    );
}

/// Onde fica a aba `index` (para apagar a linha embaixo da aberta).
fn active_rect(index: usize, bar: Rect, tab_w: f32) -> Rect {
    let x = bar.x + 4.0 + index as f32 * (tab_w + 2.0);
    Rect::new(x, bar.y + 3.0, tab_w, TAB_BAR_H - 3.0)
}

fn draw_tab(explorer: &mut Explorer, ui: &mut Ui, index: usize, rect: Rect) {
    let id = ui.next_id("tab");
    let resp = ui.interact(id, rect);
    let active = index == explorer.active;
    if active {
        ui.fill(rect, PANE_BG);
        // Bordas finas em volta da aba aberta (sem a de baixo).
        ui.fill(Rect::new(rect.x, rect.y, rect.w, 1.0), HEADER_LINE);
        ui.fill(Rect::new(rect.x, rect.y, 1.0, rect.h), HEADER_LINE);
        ui.fill(Rect::new(rect.x + rect.w - 1.0, rect.y, 1.0, rect.h), HEADER_LINE);
    } else if resp.hovered {
        ui.fill(rect, HOVER);
    }
    let location = explorer.tabs[index].location.clone();
    let icon_y = rect.y + (rect.h - SMALL_ICON) / 2.0;
    draw_place_icon(explorer, ui, &location, rect.x + 8.0, icon_y, SMALL_ICON);
    let title = explorer.title_of(&location);
    let color = if active { TEXT_COLOR } else { DIM_TEXT };
    let text_box = Rect::new(rect.x, rect.y, rect.w - CLOSE_W - 4.0, rect.h);
    ui.draw_text_in(&title, text_box, rect.x + 30.0, TEXT, color);

    // O "×" aparece na aba aberta e na com o mouse em cima.
    let close = Rect::new(
        rect.x + rect.w - CLOSE_W - 4.0,
        rect.y + 3.0,
        CLOSE_W,
        rect.h - 6.0,
    );
    let mut close_clicked = false;
    if (active || resp.hovered) && explorer.tabs.len() > 1 {
        let on_close = ui.pointer().is_some_and(|p| close.contains(p));
        if on_close {
            ui.fill(close, HOVER);
        }
        draw_cross(ui, close, color);
        close_clicked = resp.clicked && on_close;
    }
    let middle_click = ui
        .input()
        .buttons
        .iter()
        .any(|b| b.button == MouseButton::Middle && b.pressed);
    if close_clicked || (middle_click && resp.hovered) {
        explorer.actions.push(Action::CloseTab(index));
    } else if resp.clicked {
        explorer.actions.push(Action::SwitchTab(index));
    }
}

/// Um "×" de 7×7 no meio do retângulo.
fn draw_cross(ui: &mut Ui, area: Rect, color: clover_ui::Color) {
    let x = (area.x + area.w / 2.0 - 3.0).round();
    let y = (area.y + area.h / 2.0 - 3.0).round();
    for i in 0..7 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + i, 1.0, 1.0), color);
        ui.fill(Rect::new(x + 6.0 - i, y + i, 1.0, 1.0), color);
    }
}
