//! O painel "Folders" (a árvore de pastas à esquerda): uma linha por pasta, com a
//! setinha de abrir/fechar, o ícone e o nome. Clicar na linha vai para a pasta;
//! clicar na setinha só abre ou fecha. O lugar mostrado fica destacado.

use clover_ui::{Rect, Ui};

use crate::app::Explorer;
use crate::commands::Action;
use crate::item_icons::draw_place_icon;
use crate::style::{DIM_TEXT, HOVER, ROW_H, SELECTED, SELECTED_HOVER, SMALL_ICON, TEXT, TEXT_COLOR};
use crate::tree::TreeRow;

/// Recuo de cada nível e largura da área da setinha.
const INDENT: f32 = 14.0;
const EXPANDER_W: f32 = 16.0;

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let roots = explorer.tree_roots();
    let drives = explorer.drive_roots();
    let show_hidden = explorer.show_hidden;
    let rows = explorer.tree.rows(&roots, &drives, show_hidden);
    ui.space(4.0);
    ui.scroll_area("folders", 0.0, |ui| {
        for row in &rows {
            draw_row(explorer, ui, row);
        }
    });
}

fn draw_row(explorer: &mut Explorer, ui: &mut Ui, row: &TreeRow) {
    let rect = ui.allocate_tight(0.0, ROW_H);
    let id = ui.next_id(&row.label);
    let resp = ui.interact(id, rect);
    let current = row.path == explorer.location();
    let background = match (current, resp.hovered) {
        (true, true) => Some(SELECTED_HOVER),
        (true, false) => Some(SELECTED),
        (false, true) => Some(HOVER),
        (false, false) => None,
    };
    if let Some(color) = background {
        ui.fill(rect, color);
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
    let text_x = icon_x + SMALL_ICON + 6.0;
    ui.draw_text_in(&row.label, rect, text_x, TEXT, TEXT_COLOR);

    // Arrastando itens por cima de uma pasta da árvore: ela é o destino.
    if resp.hovered && explorer.dragging(ui) && explorer.can_drop_on(&row.path) {
        explorer.drop_target = Some(row.path.clone());
        let accent = ui.theme().colors.accent;
        ui.stroke(rect, 1.0, accent);
    }
    let on_expander = ui.pointer().is_some_and(|p| expander.contains(p));
    if resp.clicked && row.expandable && on_expander {
        explorer.actions.push(Action::ToggleFolder(row.path.clone()));
    } else if resp.clicked {
        explorer.actions.push(Action::GoTo(row.path.clone()));
    }
    if ui.right_clicked(rect)
        && let Some((x, y)) = ui.pointer_in_window()
    {
        explorer.actions.push(Action::TreeMenu {
            path: row.path.clone(),
            x,
            y,
        });
    }
}

/// A setinha: "›" fechada, "⌄" aberta (traços de 1 ponto, como no Windows 10).
pub fn draw_expander(ui: &mut Ui, area: Rect, expanded: bool) {
    let cx = (area.x + area.w / 2.0).round();
    let cy = (area.y + area.h / 2.0).round();
    for i in 0..4 {
        let i = i as f32;
        if expanded {
            // Ponta para baixo.
            ui.fill(Rect::new(cx - 3.0 + i, cy - 2.0 + i, 1.0, 1.0), DIM_TEXT);
            ui.fill(Rect::new(cx + 3.0 - i, cy - 2.0 + i, 1.0, 1.0), DIM_TEXT);
        } else {
            // Ponta para a direita.
            ui.fill(Rect::new(cx - 2.0 + i, cy - 3.0 + i, 1.0, 1.0), DIM_TEXT);
            ui.fill(Rect::new(cx - 2.0 + i, cy + 3.0 - i, 1.0, 1.0), DIM_TEXT);
        }
    }
}
