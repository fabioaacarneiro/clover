//! A lista de arquivos da aba aberta, em detalhes (colunas Name, Type, Size, Date
//! modified, como no Explorer++; na lixeira, Original location no lugar da data).
//!
//! Mouse: clique escolhe (Ctrl soma, Shift faz faixa), duplo clique abre, botão
//! direito abre o menu de contexto. Teclado: setas, Home e End andam pela lista.
//! Renomear (F2) troca o nome da linha por um campo de digitar.

use std::time::SystemTime;

use clover_ui::{Key, Rect, Ui};

use crate::app::Explorer;
use crate::commands::Action;
use crate::item_icons::draw_entry_icon;
use crate::listing::{Entry, human_size, kind_label};
use crate::style::{
    DIM_TEXT, HEADER_H, HEADER_LINE, HOVER, PANE_BG, ROW_H, SELECTED, SELECTED_HOVER, SMALL_ICON, TEXT,
    TEXT_COLOR,
};
use crate::trash;

/// Uma coluna: título e largura (a última ocupa o resto).
struct Column {
    title: &'static str,
    width: f32,
}

fn columns(in_trash: bool) -> [Column; 4] {
    let last = if in_trash {
        "Original location"
    } else {
        "Date modified"
    };
    [
        Column {
            title: "Name",
            width: 280.0,
        },
        Column {
            title: "Type",
            width: 150.0,
        },
        Column {
            title: "Size",
            width: 90.0,
        },
        Column {
            title: last,
            width: 0.0,
        },
    ]
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let area = ui.area_rect();
    ui.fill(
        Rect::new(area.x, ui.cursor().1, area.w, area.y + area.h - ui.cursor().1),
        PANE_BG,
    );
    let in_trash = explorer.in_trash();
    draw_header(ui, &columns(in_trash));
    keyboard(explorer, ui);
    if let Some(message) = explorer.message.clone()
        && explorer.tab().entries.is_empty()
    {
        ui.space(12.0);
        ui.set_cursor(ui.cursor().0 + 16.0, ui.cursor().1);
        ui.label_dim(&message);
        return;
    }
    let entries = explorer.tab().entries.clone();
    let mut clicked_row = false;
    ui.scroll_area("files", 0.0, |ui| {
        for (index, entry) in entries.iter().enumerate() {
            clicked_row |= draw_row(explorer, ui, index, entry, in_trash);
        }
        // O espaço vazio embaixo das linhas: clique tira a escolha, botão direito
        // abre o menu do fundo.
        let rest = ui.allocate_tight(0.0, ROW_H * 3.0);
        empty_space(explorer, ui, rest, clicked_row);
    });
}

/// Os títulos das colunas, com uma linha fina entre elas.
fn draw_header(ui: &mut Ui, columns: &[Column]) {
    let bar = ui.allocate_tight(0.0, HEADER_H);
    let mut x = bar.x;
    for column in columns {
        let width = if column.width > 0.0 {
            column.width
        } else {
            (bar.x + bar.w - x).max(0.0)
        };
        let cell = Rect::new(x, bar.y, width, bar.h);
        ui.draw_text_in(column.title, cell, x + 8.0, TEXT, DIM_TEXT);
        if column.width > 0.0 {
            ui.fill(
                Rect::new(x + width - 1.0, bar.y + 4.0, 1.0, bar.h - 8.0),
                HEADER_LINE,
            );
        }
        x += width;
    }
    ui.fill(Rect::new(bar.x, bar.y + bar.h - 1.0, bar.w, 1.0), HEADER_LINE);
}

/// Uma linha da lista. Devolve se o mouse clicou nela (de qualquer botão).
fn draw_row(explorer: &mut Explorer, ui: &mut Ui, index: usize, entry: &Entry, in_trash: bool) -> bool {
    let rect = ui.allocate_tight(0.0, ROW_H);
    let id = ui.next_id(&entry.name);
    let resp = ui.interact(id, rect);
    let selected = explorer.tab().selection.contains(&entry.name);
    let background = match (selected, resp.hovered) {
        (true, true) => Some(SELECTED_HOVER),
        (true, false) => Some(SELECTED),
        (false, true) => Some(HOVER),
        (false, false) => None,
    };
    if let Some(color) = background {
        ui.fill(rect, color);
    }

    let cols = columns(in_trash);
    let icon_y = rect.y + (ROW_H - SMALL_ICON) / 2.0;
    draw_entry_icon(explorer, ui, entry, rect.x + 6.0, icon_y, SMALL_ICON);
    let name_x = rect.x + 6.0 + SMALL_ICON + 6.0;
    let name_w = cols[0].width - (name_x - rect.x) - 4.0;
    let renaming_here = explorer.renaming.as_ref().is_some_and(|r| r.index == index);
    if renaming_here {
        rename_field(explorer, ui, name_x, rect.y, name_w);
    } else {
        let name_box = Rect::new(rect.x, rect.y, cols[0].width - 4.0, rect.h);
        ui.draw_text_in(&entry.name, name_box, name_x, TEXT, TEXT_COLOR);
    }
    let mut x = rect.x + cols[0].width;
    let last = if in_trash {
        original_location(entry)
    } else {
        entry.modified.map(format_date).unwrap_or_default()
    };
    let size = if entry.is_dir {
        String::new()
    } else {
        human_size(entry.size)
    };
    let texts = [kind_label(entry), size, last];
    for (column, text) in cols[1..].iter().zip(texts) {
        let width = if column.width > 0.0 {
            column.width
        } else {
            (rect.x + rect.w - x).max(0.0)
        };
        let cell = Rect::new(x, rect.y, width - 4.0, rect.h);
        ui.draw_text_in(&text, cell, x + 8.0, TEXT, DIM_TEXT);
        x += width;
    }

    let input = ui.input().clone();
    if resp.clicked && !renaming_here {
        let names = explorer.tab().names();
        let tab = explorer.tab_mut();
        tab.selection.click(&names, &entry.name, input.ctrl, input.shift);
    }
    if resp.double_clicked && !renaming_here {
        explorer.actions.push(Action::Open(index));
    }
    let right = ui.right_clicked(rect);
    if right {
        // O botão direito num item fora da escolha escolhe só ele (como no Windows).
        if !selected {
            explorer.tab_mut().selection.set(&entry.name);
        }
        if let Some((x, y)) = ui.pointer_in_window() {
            explorer.actions.push(Action::ListMenu { x, y, on_item: true });
        }
    }
    resp.clicked || right
}

/// O campo de renomear no lugar do nome. Enter (ou clique fora) troca o nome; Esc
/// desiste.
fn rename_field(explorer: &mut Explorer, ui: &mut Ui, x: f32, y: f32, width: f32) {
    let Some(rename) = explorer.renaming.as_mut() else {
        return;
    };
    let (saved_x, saved_y) = ui.cursor();
    // O campo tem 32 de altura; a linha, 22: sobe um pouco para ficar no meio.
    ui.set_cursor(x - 6.0, y - 5.0);
    if !rename.focused {
        ui.focus_text("rename");
        rename.focused = true;
    }
    ui.text_input_width("rename", &mut rename.name, "", width.max(60.0));
    ui.set_cursor(saved_x, saved_y);
    let focused = ui.is_focused("rename");
    if focused && ui.key_pressed(Key::Enter) {
        explorer
            .actions
            .push(Action::Command("file.finish_rename".into()));
        ui.clear_focus();
    } else if focused && ui.key_pressed(Key::Escape) {
        explorer
            .actions
            .push(Action::Command("file.cancel_rename".into()));
        ui.clear_focus();
    } else if !focused {
        // Clicou fora do campo: vale o nome digitado.
        explorer
            .actions
            .push(Action::Command("file.finish_rename".into()));
    }
}

/// O espaço vazio embaixo das linhas.
fn empty_space(explorer: &mut Explorer, ui: &mut Ui, rest: Rect, clicked_row: bool) {
    let id = ui.next_id("empty-space");
    let resp = ui.interact(id, rest);
    if resp.clicked && !clicked_row {
        explorer.tab_mut().selection.clear();
    }
    if ui.right_clicked(rest) && !clicked_row {
        explorer.tab_mut().selection.clear();
        if let Some((x, y)) = ui.pointer_in_window() {
            explorer.actions.push(Action::ListMenu { x, y, on_item: false });
        }
    }
}

/// Setas, Home e End mudam o item escolhido (Shift estende a escolha).
fn keyboard(explorer: &mut Explorer, ui: &mut Ui) {
    if ui.typing() || explorer.menu.is_open() || explorer.tab().entries.is_empty() {
        return;
    }
    let count = explorer.tab().entries.len();
    let current = explorer.tab().main_index();
    let mut target = None;
    for key in ui.input().keys.clone() {
        target = match key {
            Key::Down => Some(current.map_or(0, |i| (i + 1).min(count - 1))),
            Key::Up => Some(current.map_or(0, |i| i.saturating_sub(1))),
            Key::Home => Some(0),
            Key::End => Some(count - 1),
            _ => target,
        };
    }
    let Some(index) = target else {
        return;
    };
    let shift = ui.input().shift;
    let names = explorer.tab().names();
    let name = names[index].clone();
    explorer.tab_mut().selection.click(&names, &name, false, shift);
    ui.request_repaint();
}

/// A data no formato curto `2026-11-28 14:03` (hora local).
pub fn format_date(time: SystemTime) -> String {
    let local: chrono::DateTime<chrono::Local> = time.into();
    local.format("%Y-%m-%d %H:%M").to_string()
}

/// Na lixeira: de onde o item veio.
fn original_location(entry: &Entry) -> String {
    let trash_dir = trash::trash_dir();
    match trash::original_path(&trash_dir, &entry.name) {
        Some(path) => path.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        None => String::new(),
    }
}
