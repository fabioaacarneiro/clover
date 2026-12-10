//! Desenho da caixinha dos ícones escondidos da bandeja (a seta "^" do painel, como
//! no Windows 10): os ícones em fileiras de até 5, cada um num quadrado de 40×40.
//! As posições são puras (`size`, `cell_at`): o compositor usa as mesmas para saber
//! em que ícone o mouse está.

use clover_config::Theme;
use tiny_skia::Pixmap;

use crate::Color;
use crate::draw_list::DrawList;
use crate::text::Text;

/// Quantos ícones por fileira.
pub const COLUMNS: usize = 5;
/// O lado do quadrado de cada ícone.
pub const CELL: i32 = 40;
/// Margem por dentro da borda.
pub const PAD: i32 = 4;

const BORDER: Color = Color::hex(0x474747);

/// Largura e altura da caixinha para `count` ícones.
pub fn size(count: usize) -> (i32, i32) {
    let count = count.max(1);
    let columns = count.min(COLUMNS) as i32;
    let rows = count.div_ceil(COLUMNS) as i32;
    (columns * CELL + 2 * PAD, rows * CELL + 2 * PAD)
}

/// O quadrado do ícone `i`: `[x, y, largura, altura]` a partir do canto da caixinha.
pub fn cell_rect(i: usize) -> [i32; 4] {
    let column = (i % COLUMNS) as i32;
    let row = (i / COLUMNS) as i32;
    [PAD + column * CELL, PAD + row * CELL, CELL, CELL]
}

/// O ícone em `(x, y)` (a partir do canto da caixinha), se houver.
pub fn cell_at(count: usize, x: i32, y: i32) -> Option<usize> {
    (0..count).find(|i| {
        let [cx, cy, w, h] = cell_rect(*i);
        x >= cx && x < cx + w && y >= cy && y < cy + h
    })
}

/// Desenha a caixinha: cada ícone (imagem já no tamanho, ou a inicial do nome).
pub fn render(
    text: &mut Text,
    theme: &Theme,
    scale: f64,
    icons: &[(Option<&Pixmap>, &str)],
    hover: Option<usize>,
) -> DrawList {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let (w, h) = size(icons.len());
    let mut list = DrawList::new(px(w) as u32, px(h) as u32);
    list.rect(0, 0, px(w), px(h), theme.colors.menu);
    for (i, icon) in icons.iter().enumerate() {
        let area = cell_rect(i).map(px);
        super::draw_tray_icon(&mut list, text, area, *icon, hover == Some(i), scale, theme);
    }
    list.stroke(0, 0, px(w), px(h), px(1).max(1), BORDER);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_of_five() {
        assert_eq!(size(3), (3 * CELL + 2 * PAD, CELL + 2 * PAD));
        assert_eq!(size(7), (5 * CELL + 2 * PAD, 2 * CELL + 2 * PAD));
        // O sexto ícone começa a segunda fileira.
        assert_eq!(cell_rect(5), [PAD, PAD + CELL, CELL, CELL]);
        assert_eq!(cell_at(7, PAD + CELL + 1, PAD + CELL + 1), Some(6));
        assert_eq!(cell_at(7, PAD + 3 * CELL + 1, PAD + CELL + 1), None);
    }
}
