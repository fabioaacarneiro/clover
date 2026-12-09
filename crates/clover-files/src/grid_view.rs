//! Os modos em grade (Thumbnails, Tiles, Icons, Small Icons: os itens em linhas, da
//! esquerda para a direita) e o modo List (em colunas, de cima para baixo, rolando
//! para os lados). Cada item é uma célula do tamanho do modo (`view_mode.rs`).

use clover_ui::{Rect, Ui};

use crate::app::Explorer;
use crate::arrange::group_entries;
use crate::columns::Column;
use crate::columns::cell_text;
use crate::file_view::{empty_space, group_header, is_renaming, item_interaction, rename_field};
use crate::item_icons::draw_entry_icon;
use crate::listing::Entry;
use crate::style::{DIM_TEXT, SMALL_ICON, TEXT};
use crate::thumbs::is_picture;
use crate::view_mode::{ViewMode, cells_per_line};

/// Thumbnails, Tiles, Icons ou Small Icons, com os grupos (se houver).
pub fn draw_grid(explorer: &mut Explorer, ui: &mut Ui, mode: ViewMode) {
    let entries = explorer.tab().entries.clone();
    let today = chrono::Local::now().date_naive();
    let groups = group_entries(&entries, explorer.tab().group_by, today);
    let (cell_w, cell_h) = mode.cell_size();
    let mut clicked_item = false;
    ui.scroll_area("grid", 0.0, |ui| {
        let per_line = cells_per_line(ui.area_rect().w - 8.0, cell_w);
        for group in &groups {
            if !group.title.is_empty() {
                group_header(ui, &group.title);
            }
            // Uma linha de células por vez.
            for line in group.items.chunks(per_line) {
                let row = ui.allocate_tight(0.0, cell_h);
                for (column, &index) in line.iter().enumerate() {
                    let cell = Rect::new(
                        row.x + 4.0 + column as f32 * cell_w,
                        row.y,
                        cell_w - 4.0,
                        cell_h - 4.0,
                    );
                    clicked_item |= item_interaction(explorer, ui, index, &entries[index], cell);
                    draw_cell(explorer, ui, mode, index, &entries[index], cell);
                }
            }
        }
        let rest = ui.allocate_tight(0.0, cell_h * 2.0);
        empty_space(explorer, ui, rest, clicked_item);
    });
}

/// O modo List: ícone pequeno e nome, em colunas de cima para baixo; quando a altura
/// acaba, a próxima coluna (rola para os lados). Sem grupos (como no Windows, os
/// grupos ficam para os outros modos).
pub fn draw_list(explorer: &mut Explorer, ui: &mut Ui) {
    let entries = explorer.tab().entries.clone();
    let (cell_w, cell_h) = ViewMode::List.cell_size();
    let mut clicked_item = false;
    ui.scroll_area_horizontal("list", |ui| {
        let area = ui.area_rect();
        let per_column = ((area.h / cell_h).floor() as usize).max(1);
        for (index, entry) in entries.iter().enumerate() {
            let column = index / per_column;
            let line = index % per_column;
            let cell = Rect::new(
                area.x + 4.0 + column as f32 * cell_w,
                area.y + line as f32 * cell_h,
                cell_w - 4.0,
                cell_h,
            );
            clicked_item |= item_interaction(explorer, ui, index, entry, cell);
            draw_cell(explorer, ui, ViewMode::List, index, entry, cell);
        }
        let columns = entries.len().div_ceil(per_column);
        let content_w = 8.0 + columns as f32 * cell_w;
        // O espaço que sobra à direita da última coluna conta como fundo.
        let rest = Rect::new(area.x + content_w, area.y, (area.w - content_w).max(0.0), area.h);
        empty_space(explorer, ui, rest, clicked_item);
        content_w
    });
}

/// O desenho de um item numa célula, conforme o modo.
fn draw_cell(explorer: &mut Explorer, ui: &mut Ui, mode: ViewMode, index: usize, entry: &Entry, cell: Rect) {
    match mode {
        ViewMode::Thumbnails | ViewMode::Icons => icon_above_name(explorer, ui, mode, index, entry, cell),
        ViewMode::Tiles => tile(explorer, ui, index, entry, cell),
        _ => icon_beside_name(explorer, ui, index, entry, cell),
    }
}

/// Thumbnails e Icons: o ícone (ou a miniatura da foto) em cima, o nome embaixo,
/// no meio da célula.
fn icon_above_name(
    explorer: &mut Explorer,
    ui: &mut Ui,
    mode: ViewMode,
    index: usize,
    entry: &Entry,
    cell: Rect,
) {
    let size = mode.icon_size();
    let icon_x = cell.x + (cell.w - size) / 2.0;
    let icon_y = cell.y + 6.0;
    let drew_thumbnail =
        mode == ViewMode::Thumbnails && draw_thumbnail(explorer, ui, entry, icon_x, icon_y, size);
    if !drew_thumbnail {
        draw_entry_icon(explorer, ui, entry, icon_x, icon_y, size);
    }
    let name_y = icon_y + size + 4.0;
    if is_renaming(explorer, index) {
        rename_field(explorer, ui, cell.x, name_y - 6.0, cell.w);
        return;
    }
    let (text_w, _) = ui.measure(&entry.name, TEXT);
    let max_w = cell.w - 8.0;
    // Nome curto no meio; comprido começa na esquerda e termina em "…".
    let name_x = cell.x + 4.0 + ((max_w - text_w) / 2.0).max(0.0);
    ui.draw_text(
        &entry.name,
        name_x,
        name_y,
        TEXT,
        explorer.name_color(entry),
        Some(max_w),
    );
}

/// A miniatura de uma foto no quadrado do ícone (mantém a proporção). Devolve se
/// desenhou (até ficar pronta, ou se não é foto, fica o ícone).
fn draw_thumbnail(explorer: &mut Explorer, ui: &mut Ui, entry: &Entry, x: f32, y: f32, size: f32) -> bool {
    if entry.is_dir || !is_picture(&entry.path) {
        return false;
    }
    let px = (size as f64 * ui.scale()).round() as u32;
    let Some(thumb) = explorer.thumbs.get(&entry.path, px) else {
        return false;
    };
    let thumb = thumb.clone();
    let scale = ui.scale() as f32;
    let offset_x = (size - thumb.width() as f32 / scale) / 2.0;
    let offset_y = (size - thumb.height() as f32 / scale) / 2.0;
    ui.draw_image(&thumb, x + offset_x, y + offset_y);
    true
}

/// Tiles: o ícone médio à esquerda e, ao lado, o nome, o tipo e o tamanho.
fn tile(explorer: &mut Explorer, ui: &mut Ui, index: usize, entry: &Entry, cell: Rect) {
    let size = ViewMode::Tiles.icon_size();
    let icon_y = cell.y + (cell.h - size) / 2.0;
    draw_entry_icon(explorer, ui, entry, cell.x + 6.0, icon_y, size);
    let text_x = cell.x + 6.0 + size + 10.0;
    let max_w = (cell.x + cell.w - text_x - 4.0).max(0.0);
    if is_renaming(explorer, index) {
        rename_field(explorer, ui, text_x - 6.0, cell.y + 2.0, max_w);
        return;
    }
    let kind = cell_text(entry, Column::Type, &explorer.owners, "");
    let size_text = cell_text(entry, Column::Size, &explorer.owners, "");
    ui.draw_text(
        &entry.name,
        text_x,
        cell.y + 6.0,
        TEXT,
        explorer.name_color(entry),
        Some(max_w),
    );
    ui.draw_text(&kind, text_x, cell.y + 24.0, TEXT, DIM_TEXT, Some(max_w));
    ui.draw_text(&size_text, text_x, cell.y + 42.0, TEXT, DIM_TEXT, Some(max_w));
}

/// Small Icons e List: o ícone pequeno e o nome ao lado.
fn icon_beside_name(explorer: &mut Explorer, ui: &mut Ui, index: usize, entry: &Entry, cell: Rect) {
    let icon_y = cell.y + (cell.h - SMALL_ICON) / 2.0;
    draw_entry_icon(explorer, ui, entry, cell.x + 4.0, icon_y, SMALL_ICON);
    let name_x = cell.x + 4.0 + SMALL_ICON + 6.0;
    if is_renaming(explorer, index) {
        rename_field(explorer, ui, name_x - 6.0, cell.y - 5.0, cell.x + cell.w - name_x);
        return;
    }
    let name_box = Rect::new(cell.x, cell.y, cell.w - 4.0, cell.h);
    ui.draw_text_in(&entry.name, name_box, name_x, TEXT, explorer.name_color(entry));
}
