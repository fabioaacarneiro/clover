//! O painel de detalhes embaixo da lista (a "display window" do Explorer++): o
//! ícone grande e as informações do item escolhido (nome, tipo, tamanho, data; num
//! disco, o espaço livre com a barra). Com vários escolhidos, quantos e o tamanho
//! somado; sem escolha, o lugar mostrado.

use clover_ui::{Color, Rect, Ui};

use crate::app::Explorer;
use crate::drives::{almost_full, free_text, used_fraction};
use crate::file_view::format_date;
use crate::item_icons::{draw_entry_icon, draw_place_icon};
use crate::listing::{Entry, human_size, kind_label};
use crate::ops::items_label;
use crate::style::{BIG_ICON, DIM_TEXT, TEXT, TEXT_COLOR};
use crate::thumbs::is_picture;

/// Altura de uma linha de texto e largura de cada coluna.
const LINE_H: f32 = 18.0;
const COLUMN_W: f32 = 300.0;
/// A barra de espaço usado do disco (as cores do Windows 10: azul, vermelho cheio).
const BAR_W: f32 = 200.0;
const BAR_H: f32 = 10.0;
const BAR_FILL: Color = Color::hex(0x26A0DA);
const BAR_FULL: Color = Color::hex(0xDA2626);
const BAR_TRACK: Color = Color::hex(0x3A3A3A);

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let area = ui.area_rect();
    let icon_x = area.x + 16.0;
    let icon_y = area.y + ((area.h - BIG_ICON) / 2.0).clamp(6.0, 14.0);
    let text_x = icon_x + BIG_ICON + 16.0;
    let selected = explorer.tab().selected_entries();
    let lines = match selected.as_slice() {
        [] => {
            let location = explorer.location().to_path_buf();
            draw_place_icon(explorer, ui, &location, icon_x, icon_y, BIG_ICON);
            let count = explorer.tab().entries.len();
            vec![explorer.title_of(&location), items_label(count)]
        }
        [entry] => {
            draw_preview(explorer, ui, entry, icon_x, icon_y);
            entry_lines(explorer, entry)
        }
        many => {
            draw_entry_icon(explorer, ui, &many[0], icon_x, icon_y, BIG_ICON);
            let total: u64 = many.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
            vec![
                format!("{} selected", items_label(many.len())),
                format!("Total size: {}", human_size(total)),
            ]
        }
    };
    // As linhas descem e passam para a coluna seguinte quando não cabem (como no
    // Explorer++): o painel baixo continua mostrando tudo.
    let rows_per_column = (((area.y + area.h - icon_y) / LINE_H).floor() as usize).max(1);
    let mut y = icon_y;
    for (i, line) in lines.iter().enumerate() {
        let column = i / rows_per_column;
        let x = text_x + column as f32 * COLUMN_W;
        y = icon_y + (i % rows_per_column) as f32 * LINE_H;
        let color = if i == 0 { TEXT_COLOR } else { DIM_TEXT };
        let max_w = (area.x + area.w - x - 8.0).clamp(0.0, COLUMN_W - 16.0);
        ui.draw_text(line, x, y, TEXT, color, Some(max_w));
    }
    y += LINE_H;
    // Um disco escolhido (em This PC): a barra do espaço usado.
    if let [entry] = selected.as_slice()
        && let Some(drive) = explorer.drives.at(&entry.path)
        && drive.path == entry.path
        && drive.total > 0
    {
        let bar = Rect::new(text_x, y + 2.0, BAR_W, BAR_H);
        ui.fill(bar, BAR_TRACK);
        let fill = if almost_full(drive.free, drive.total) {
            BAR_FULL
        } else {
            BAR_FILL
        };
        let used = (BAR_W * used_fraction(drive.free, drive.total)).round();
        ui.fill(Rect::new(bar.x, bar.y, used, bar.h), fill);
    }
}

/// Uma foto mostra a miniatura dela (lida numa thread; até ficar pronta, o ícone);
/// os outros itens, o ícone grande.
fn draw_preview(explorer: &mut Explorer, ui: &mut Ui, entry: &Entry, x: f32, y: f32) {
    let px = (BIG_ICON as f64 * ui.scale()).round() as u32;
    if !entry.is_dir
        && is_picture(&entry.path)
        && let Some(thumb) = explorer.thumbs.get(&entry.path, px)
    {
        // A miniatura mantém a proporção: centraliza no quadrado do ícone.
        let thumb = thumb.clone();
        let scale = ui.scale() as f32;
        let offset_x = (BIG_ICON - thumb.width() as f32 / scale) / 2.0;
        let offset_y = (BIG_ICON - thumb.height() as f32 / scale) / 2.0;
        ui.draw_image(&thumb, x + offset_x, y + offset_y);
        return;
    }
    draw_entry_icon(explorer, ui, entry, x, y, BIG_ICON);
}

/// As linhas de um item só: nome, tipo, tamanho e data (num disco, o espaço livre).
fn entry_lines(explorer: &Explorer, entry: &Entry) -> Vec<String> {
    if let Some(drive) = explorer.drives.at(&entry.path)
        && drive.path == entry.path
        && drive.total > 0
    {
        return vec![
            entry.name.clone(),
            "Drive".into(),
            free_text(drive.free, drive.total),
        ];
    }
    let mut lines = vec![entry.name.clone(), kind_label(entry)];
    if !entry.is_dir {
        lines.push(format!("Size: {}", human_size(entry.size)));
    }
    if let Some(modified) = entry.modified {
        lines.push(format!("Date modified: {}", format_date(modified)));
    }
    lines
}
