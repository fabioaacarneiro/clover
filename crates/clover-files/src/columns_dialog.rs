//! A caixa "Select Columns" (View → Select Columns...): quais colunas aparecem na
//! lista em detalhes e em que ordem. Clicar no quadradinho mostra/esconde; clicar no
//! nome escolhe a linha, que "Move Up"/"Move Down" levam para cima ou para baixo.

use clover_ui::{Color, Rect, Ui};

use crate::app::Explorer;
use crate::columns::{Column, default_columns};
use crate::style::{HOVER, SELECTED, TEXT, TEXT_COLOR};

const LINE_H: f32 = 28.0;
const BOX: f32 = 18.0;

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut chosen) = explorer.columns_dialog else {
        return;
    };
    let mut done = false;
    let height = 120.0 + LINE_H * explorer.columns.len() as f32;
    let close = ui.dialog("Select Columns", 380.0, height, |ui| {
        for index in 0..explorer.columns.len() {
            if column_line(explorer, ui, index, index == chosen) {
                chosen = index;
            }
        }
        ui.space(12.0);
        ui.row(|ui| {
            if ui.button("Move Up").clicked {
                chosen = explorer.move_column(chosen, true);
            }
            if ui.button("Move Down").clicked {
                chosen = explorer.move_column(chosen, false);
            }
            if ui.button("Reset").clicked {
                explorer.columns = default_columns();
            }
            if ui.accent_button("OK").clicked {
                done = true;
            }
        });
    });
    explorer.columns_dialog = if close || done { None } else { Some(chosen) };
}

/// Uma linha: o quadradinho e o nome da coluna. Devolve se a linha foi escolhida
/// (clique no nome); o clique no quadradinho mostra/esconde a coluna.
fn column_line(explorer: &mut Explorer, ui: &mut Ui, index: usize, chosen: bool) -> bool {
    let row = ui.allocate_tight(0.0, LINE_H);
    let id = ui.next_id("column-line");
    let resp = ui.interact(id, row);
    if chosen {
        ui.fill(row, SELECTED);
    } else if resp.hovered {
        ui.fill(row, HOVER);
    }
    let setting = explorer.columns[index].clone();
    let check_box = Rect::new(row.x + 6.0, row.y + (LINE_H - BOX) / 2.0, BOX, BOX);
    let accent = ui.theme().colors.accent;
    if setting.visible {
        ui.fill(check_box, accent);
        draw_tick(ui, check_box);
    } else {
        ui.stroke(check_box, 1.0, TEXT_COLOR);
    }
    ui.draw_text_in(
        setting.column.title(),
        row,
        check_box.x + BOX + 10.0,
        TEXT,
        TEXT_COLOR,
    );
    if !resp.clicked {
        return false;
    }
    let on_box = ui.pointer().is_some_and(|p| p.0 < check_box.x + BOX + 4.0);
    if on_box && setting.column != Column::Name {
        explorer.toggle_column(setting.column);
        return false;
    }
    true
}

/// O "✓" branco dentro do quadradinho (traços de 1 ponto).
fn draw_tick(ui: &mut Ui, check_box: Rect) {
    let white = Color::hex(0xFFFFFF);
    let (x, y) = (check_box.x + 4.0, check_box.y + 9.0);
    for i in 0..3 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + i, 1.0, 1.0), white);
    }
    for i in 0..7 {
        let i = i as f32;
        ui.fill(Rect::new(x + 2.0 + i, y + 2.0 - i, 1.0, 1.0), white);
    }
}
