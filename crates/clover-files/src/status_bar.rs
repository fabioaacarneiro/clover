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
    let left = match (&explorer.last_drop_target, &explorer.message) {
        (Some(target), _) => drop_text(explorer, target, ui.input().ctrl),
        (None, Some(message)) => message.clone(),
        (None, None) => items_text(explorer),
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

/// "Move to Documents" (ou "Copy to", com Ctrl, ou vindo de outro app).
fn drop_text(explorer: &Explorer, target: &std::path::Path, ctrl: bool) -> String {
    let name = explorer.title_of(target);
    let from_outside = explorer.drag.is_none();
    if target == explorer.trash_files() {
        return "Move to Trash".into();
    }
    if ctrl || from_outside {
        format!("Copy to {name}")
    } else {
        format!("Move to {name}")
    }
}

/// "12 items" ou "12 items, 3 selected".
fn items_text(explorer: &Explorer) -> String {
    let tab = explorer.tab();
    let mut text = items_label(tab.entries.len());
    if !tab.selection.is_empty() {
        text = format!("{text}, {} selected", tab.selection.len());
    }
    // Com filtro, avisa (senão parece que os outros arquivos sumiram).
    if let Some(filter) = &tab.filter {
        text = format!("{text} (filter: {})", filter.pattern);
    }
    text
}
