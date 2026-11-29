//! A caixa "Copy To Folder" / "Move To Folder" (Edit, menu de contexto, barra de
//! botões): uma árvore de pastas própria (Home e This PC; a lixeira não, que tem
//! regras próprias) para escolher o destino, e o botão que copia ou move.

use std::path::PathBuf;

use clover_ui::{Rect, Ui};

use crate::app::Explorer;
use crate::folders_pane::draw_expander;
use crate::item_icons::draw_place_icon;
use crate::ops::items_label;
use crate::places;
use crate::style::{HOVER, PANE_BG, ROW_H, SELECTED, SMALL_ICON, TEXT, TEXT_COLOR};
use crate::tree::{FolderTree, Root, TreeRow};

const INDENT: f32 = 14.0;
const EXPANDER_W: f32 = 16.0;
const TREE_H: f32 = 260.0;

pub struct FolderPicker {
    /// O que vai ser copiado ou movido.
    pub sources: Vec<PathBuf>,
    pub cut: bool,
    /// A pasta escolhida (começa na mostrada).
    pub selected: PathBuf,
    tree: FolderTree,
}

impl FolderPicker {
    /// `roots`: as raízes que não são discos (para abrir a árvore até `start`).
    pub fn new(
        sources: Vec<PathBuf>,
        cut: bool,
        start: PathBuf,
        roots: &[PathBuf],
        drives: &[Root],
    ) -> FolderPicker {
        let mut tree = FolderTree::default();
        tree.reveal(&start, roots, drives);
        FolderPicker {
            sources,
            cut,
            selected: start,
            tree,
        }
    }
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    // Tira a caixa do `explorer` enquanto desenha (os ícones precisam dele).
    let Some(mut picker) = explorer.picker.take() else {
        return;
    };
    let roots = vec![
        Root {
            label: "Home".into(),
            path: explorer.home.clone(),
        },
        Root {
            label: "This PC".into(),
            path: places::this_pc(),
        },
    ];
    let drives = explorer.drive_roots();
    let rows = picker.tree.rows(&roots, &drives, explorer.show_hidden);
    let (title, verb) = if picker.cut {
        ("Move To Folder", "Move")
    } else {
        ("Copy To Folder", "Copy")
    };
    let question = format!(
        "Select the place to {} {} to:",
        verb.to_lowercase(),
        items_label(picker.sources.len())
    );
    let mut confirmed = false;
    let mut cancelled = false;
    let close = ui.dialog(title, 460.0, TREE_H + 150.0, |ui| {
        ui.label(&question);
        let area = Rect::new(ui.cursor().0, ui.cursor().1, ui.available_width(), TREE_H);
        ui.fill(area, PANE_BG);
        ui.scroll_area("picker-tree", TREE_H, |ui| {
            for row in &rows {
                picker_row(explorer, ui, &mut picker, row);
            }
        });
        ui.row(|ui| {
            // This PC não é pasta: não dá para copiar para lá.
            let can_confirm = !places::is_virtual(&picker.selected);
            if ui.accent_button(verb).clicked && can_confirm {
                confirmed = true;
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if confirmed {
        let dest = picker.selected.clone();
        explorer.start_job(picker.sources, dest, picker.cut);
        return;
    }
    if !(close || cancelled) {
        explorer.picker = Some(picker);
    }
}

/// Uma linha da árvore da caixa: clique escolhe, a setinha abre e fecha.
fn picker_row(explorer: &mut Explorer, ui: &mut Ui, picker: &mut FolderPicker, row: &TreeRow) {
    let rect = ui.allocate_tight(0.0, ROW_H);
    let id = ui.next_id(&row.label);
    let resp = ui.interact(id, rect);
    if row.path == picker.selected {
        ui.fill(rect, SELECTED);
    } else if resp.hovered {
        ui.fill(rect, HOVER);
    }
    let left = rect.x + 4.0 + row.depth as f32 * INDENT;
    let expander = Rect::new(left, rect.y, EXPANDER_W, rect.h);
    if row.expandable {
        draw_expander(ui, expander, row.expanded);
    }
    let icon_x = left + EXPANDER_W + 2.0;
    draw_place_icon(
        explorer,
        ui,
        &row.path,
        icon_x,
        rect.y + (ROW_H - SMALL_ICON) / 2.0,
        SMALL_ICON,
    );
    ui.draw_text_in(&row.label, rect, icon_x + SMALL_ICON + 6.0, TEXT, TEXT_COLOR);
    if !resp.clicked {
        return;
    }
    let on_expander = ui.pointer().is_some_and(|p| expander.contains(p));
    if on_expander && row.expandable {
        picker.tree.toggle(&row.path);
    } else {
        picker.selected = row.path.clone();
    }
}
