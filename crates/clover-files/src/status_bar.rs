//! A barra de status (embaixo de tudo): quantos itens e quantos escolhidos (ou o
//! aviso da última ação) à esquerda; o espaço livre do disco à direita.

use clover_ui::{Rect, Ui};

use crate::app::Explorer;
use crate::drives::short_size;
use crate::ops::items_label;
use crate::style::{DIM_TEXT, LINE, SMALL};

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let area = ui.area_rect();
    ui.fill(Rect::new(area.x, area.y, area.w, 1.0), LINE);
    let left = match &explorer.message {
        Some(message) => message.clone(),
        None => items_text(explorer),
    };
    ui.draw_text_in(&left, area, area.x + 10.0, SMALL, DIM_TEXT);
    let location = explorer.location().to_path_buf();
    if let Some(drive) = explorer.drives.at(&location)
        && drive.total > 0
    {
        let right = format!("Free space: {}", short_size(drive.free));
        let (width, _) = ui.measure(&right, SMALL);
        ui.draw_text_in(&right, area, area.x + area.w - width - 12.0, SMALL, DIM_TEXT);
    }
}

/// "12 items" ou "12 items, 3 selected".
fn items_text(explorer: &Explorer) -> String {
    let tab = explorer.tab();
    let total = items_label(tab.entries.len());
    match tab.selection.len() {
        0 => total,
        chosen => format!("{total}, {chosen} selected"),
    }
}
