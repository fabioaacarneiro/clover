//! A página inicial ("Windows Settings"): o título e a busca centralizados e, embaixo,
//! a grade das categorias. Cada ladrilho tem o ícone, o nome e uma descrição curta, e
//! ganha um contorno claro com o mouse em cima (sem sombra nem animação, D7).

use clover_ui::widgets::{HEADING, TEXT, id_from};
use clover_ui::{Rect, Ui};

use crate::Settings;
use crate::catalog::{CATEGORIES, Category, Page};
use crate::nav::category_icon;

/// Tamanho de um ladrilho e o espaço entre eles (pontos).
const TILE_W: f32 = 280.0;
const TILE_H: f32 = 88.0;
const GAP: f32 = 12.0;
/// Margem mínima dos lados da grade.
const MARGIN: f32 = 28.0;
/// Largura do campo de busca.
const FIND_W: f32 = 360.0;
/// Lado do ícone do ladrilho.
const TILE_ICON: f32 = 32.0;

/// Quantas colunas de ladrilhos cabem numa janela de `width` pontos (pelo menos 1).
pub fn tile_columns(width: f32) -> usize {
    let usable = width - 2.0 * MARGIN + GAP;
    ((usable / (TILE_W + GAP)).floor() as usize).max(1)
}

/// O retângulo do ladrilho número `index`, com a grade de `columns` colunas
/// centralizada numa área que começa em `(left, top)` e tem `width` de largura.
pub fn tile_rect(index: usize, columns: usize, left: f32, top: f32, width: f32) -> Rect {
    let grid_w = columns as f32 * TILE_W + (columns as f32 - 1.0) * GAP;
    let x0 = left + ((width - grid_w) / 2.0).max(0.0);
    let (column, row) = (index % columns, index / columns);
    Rect::new(
        x0 + column as f32 * (TILE_W + GAP),
        top + row as f32 * (TILE_H + GAP),
        TILE_W,
        TILE_H,
    )
}

impl Settings {
    /// Desenha a página inicial. Devolve a página escolhida (ladrilho ou busca).
    pub fn home(&mut self, ui: &mut Ui) -> Option<Page> {
        let window = ui.theme().colors.window;
        ui.fill_background(window);
        let area = ui.area_rect();
        let mut picked = None;

        // Título centralizado.
        let title = "Windows Settings";
        let (title_w, title_h) = ui.measure(title, HEADING);
        let text_color = ui.theme().colors.window_text;
        let title_y = area.y + 40.0;
        ui.draw_text(
            title,
            area.x + (area.w - title_w) / 2.0,
            title_y,
            HEADING,
            text_color,
            None,
        );

        // Busca centralizada; a lista de resultados empurra a grade.
        ui.set_cursor(area.x + (area.w - FIND_W) / 2.0, title_y + title_h + 24.0);
        if let Some(page) = self.find_box(ui, FIND_W) {
            picked = Some(page);
        }

        // A grade.
        let (_, below) = ui.cursor();
        let top = below + 32.0;
        let columns = tile_columns(area.w);
        for (index, category) in CATEGORIES.into_iter().enumerate() {
            let r = tile_rect(index, columns, area.x, top, area.w);
            if tile(ui, r, category) {
                picked = Some(category.first_page());
            }
        }
        picked
    }
}

/// Um ladrilho de categoria em `r`. Devolve se foi clicado.
fn tile(ui: &mut Ui, r: Rect, category: Category) -> bool {
    let resp = ui.interact(id_from(&format!("tile-{}", category.label())), r);
    let colors = ui.theme().colors.clone();
    if resp.hovered {
        ui.stroke(r, 1.0, colors.text_dim);
    }
    let icon_y = r.y + (r.h - TILE_ICON) / 2.0;
    ui.settings_icon(
        category_icon(category),
        r.x + 20.0,
        icon_y,
        TILE_ICON,
        colors.accent,
    );
    let text_x = r.x + 20.0 + TILE_ICON + 16.0;
    let max_w = r.x + r.w - text_x - 8.0;
    ui.draw_text(
        category.label(),
        text_x,
        r.y + 24.0,
        TEXT,
        colors.window_text,
        Some(max_w),
    );
    ui.draw_text(
        category.description(),
        text_x,
        r.y + 46.0,
        12.0,
        colors.text_dim,
        Some(max_w),
    );
    resp.clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colunas_da_grade() {
        assert_eq!(tile_columns(980.0), 3);
        assert_eq!(tile_columns(1300.0), 4);
        assert_eq!(tile_columns(600.0), 1);
        assert_eq!(tile_columns(100.0), 1);
    }

    #[test]
    fn ladrilhos_centralizados() {
        // 3 colunas em 980: a grade tem 3×280 + 2×12 = 864, sobram 58 de cada lado.
        let first = tile_rect(0, 3, 0.0, 100.0, 980.0);
        assert_eq!((first.x, first.y), (58.0, 100.0));
        let fourth = tile_rect(3, 3, 0.0, 100.0, 980.0);
        assert_eq!((fourth.x, fourth.y), (58.0, 200.0));
        let third = tile_rect(2, 3, 0.0, 100.0, 980.0);
        assert_eq!(third.x, 58.0 + 2.0 * 292.0);
    }
}
