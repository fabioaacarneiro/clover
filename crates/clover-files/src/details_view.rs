//! O modo Details: uma linha por item, com as colunas escolhidas (View → Select
//! Columns). No título das colunas: clique ordena (de novo, inverte), arrastar a
//! borda muda a largura, botão direito mostra/esconde colunas. Na lixeira aparece
//! também a coluna Original location.

use clover_ui::{Rect, Ui};

use crate::app::Explorer;
use crate::arrange::group_entries;
use crate::columns::{Column, cell_text};
use crate::commands::Action;
use crate::file_view::{
    empty_space, group_header, is_renaming, item_interaction, original_location, rename_field,
};
use crate::item_icons::draw_entry_icon;
use crate::listing::Entry;
use crate::style::{DIM_TEXT, HEADER_H, HEADER_LINE, HOVER, ROW_H, SMALL_ICON, TEXT};

/// Largura mínima de uma coluna e da faixa que pega o arrastar na borda.
const MIN_WIDTH: f32 = 40.0;
const HANDLE_W: f32 = 6.0;

/// Uma coluna mostrada: qual, a largura e o lugar dela em `explorer.columns`
/// (`None` para a Original location da lixeira, que não se escolhe).
struct Shown {
    column: Column,
    width: f32,
    setting: Option<usize>,
}

/// As colunas visíveis, na ordem (na lixeira, Original location logo depois do nome).
fn shown_columns(explorer: &Explorer) -> Vec<Shown> {
    let mut shown = Vec::new();
    for (index, setting) in explorer.columns.iter().enumerate() {
        if !setting.visible {
            continue;
        }
        shown.push(Shown {
            column: setting.column,
            width: setting.width,
            setting: Some(index),
        });
        if setting.column == Column::Name && explorer.in_trash() {
            shown.push(Shown {
                column: Column::OriginalLocation,
                width: Column::OriginalLocation.default_width(),
                setting: None,
            });
        }
    }
    shown
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let columns = shown_columns(explorer);
    draw_header(explorer, ui, &columns);
    let entries = explorer.tab().entries.clone();
    let today = chrono::Local::now().date_naive();
    let groups = group_entries(&entries, explorer.tab().group_by, today);
    let mut clicked_item = false;
    ui.scroll_area("details", 0.0, |ui| {
        for group in &groups {
            if !group.title.is_empty() {
                group_header(ui, &group.title);
            }
            for &index in &group.items {
                clicked_item |= draw_row(explorer, ui, index, &entries[index], &columns);
            }
        }
        let rest = ui.allocate_tight(0.0, ROW_H * 3.0);
        empty_space(explorer, ui, rest, clicked_item);
    });
}

/// Os títulos das colunas.
fn draw_header(explorer: &mut Explorer, ui: &mut Ui, columns: &[Shown]) {
    let bar = ui.allocate_tight(0.0, HEADER_H);
    let (sort, ascending) = (explorer.tab().sort, explorer.tab().ascending);
    let mut x = bar.x;
    for (number, shown) in columns.iter().enumerate() {
        let cell = Rect::new(x, bar.y, shown.width, bar.h);
        x += shown.width;
        // O título primeiro e a borda depois: apertando na borda, quem fica com o
        // clique é ela (arrastar), não o título (ordenar). A borda da coluna anterior
        // passa um pouco para dentro deste título: a área de clique dele começa depois
        // dela (senão a metade direita da borda ordenava em vez de arrastar).
        let left_inset = if number == 0 { 0.0 } else { HANDLE_W / 2.0 };
        let clickable = Rect::new(cell.x + left_inset, cell.y, cell.w - left_inset, cell.h);
        let id = ui.next_id(shown.column.title());
        let resp = ui.interact(id, clickable);
        let handle = Rect::new(cell.x + cell.w - HANDLE_W / 2.0, cell.y, HANDLE_W, cell.h);
        let handle_id = ui.next_id("column-edge");
        let handle_resp = ui.interact(handle_id, handle);
        if resp.hovered && !handle_resp.hovered {
            ui.fill(cell, HOVER);
        }
        ui.draw_text_in(shown.column.title(), cell, cell.x + 8.0, TEXT, DIM_TEXT);
        if shown.column == sort {
            draw_sort_arrow(ui, cell, ascending);
        }
        ui.fill(
            Rect::new(cell.x + cell.w - 1.0, cell.y + 4.0, 1.0, cell.h - 8.0),
            HEADER_LINE,
        );
        if resp.clicked {
            let command = format!("sort.{}", shown.column.id());
            explorer.actions.push(Action::Command(command));
        }
        if handle_resp.down_or_clicked()
            && let (Some(index), Some((pointer_x, _))) = (shown.setting, ui.pointer())
        {
            explorer.columns[index].width = (pointer_x - cell.x).max(MIN_WIDTH).round();
            ui.request_repaint();
        }
    }
    if ui.right_clicked(bar)
        && let Some((x, y)) = ui.pointer_in_window()
    {
        explorer.actions.push(Action::HeaderMenu { x, y });
    }
    ui.fill(Rect::new(bar.x, bar.y + bar.h - 1.0, bar.w, 1.0), HEADER_LINE);
}

/// A setinha da ordem no canto direito do título: "^" de A a Z, "v" de Z a A.
fn draw_sort_arrow(ui: &mut Ui, cell: Rect, ascending: bool) {
    let x = (cell.x + cell.w - 18.0).round();
    let y = (cell.y + cell.h / 2.0 - 2.0).round();
    for i in 0..4 {
        let i = i as f32;
        let row = if ascending { y + 3.0 - i } else { y + i };
        ui.fill(Rect::new(x + i, row, 1.0, 1.0), DIM_TEXT);
        ui.fill(Rect::new(x + 6.0 - i, row, 1.0, 1.0), DIM_TEXT);
    }
}

/// Uma linha. Devolve se o mouse clicou nela.
fn draw_row(explorer: &mut Explorer, ui: &mut Ui, index: usize, entry: &Entry, columns: &[Shown]) -> bool {
    let rect = ui.allocate_tight(0.0, ROW_H);
    let clicked = item_interaction(explorer, ui, index, entry, rect);
    let origin = if explorer.in_trash() {
        original_location(entry)
    } else {
        String::new()
    };
    let mut x = rect.x;
    for shown in columns {
        let cell = Rect::new(x, rect.y, shown.width - 4.0, rect.h);
        x += shown.width;
        if shown.column != Column::Name {
            let text = cell_text(entry, shown.column, &explorer.owners, &origin);
            ui.draw_text_in(&text, cell, cell.x + 8.0, TEXT, DIM_TEXT);
            continue;
        }
        let icon_y = rect.y + (ROW_H - SMALL_ICON) / 2.0;
        draw_entry_icon(explorer, ui, entry, cell.x + 6.0, icon_y, SMALL_ICON);
        let name_x = cell.x + 6.0 + SMALL_ICON + 6.0;
        if is_renaming(explorer, index) {
            // O campo tem 32 de altura; a linha, 22: sobe um pouco para ficar no meio.
            rename_field(explorer, ui, name_x - 6.0, rect.y - 5.0, cell.x + cell.w - name_x);
        } else {
            ui.draw_text_in(&entry.name, cell, name_x, TEXT, explorer.name_color(entry));
        }
    }
    clicked
}
