//! Menu de contexto (o clique direito na bandeja), no visual do Windows 10 escuro:
//! fundo cinza-escuro chapado com borda fina, linhas de 28 pontos, separadores finos,
//! marca de "ligado" à esquerda e seta de submenu à direita. Sem sombra (D7).
//!
//! As medidas (`row_tops`, `menu_height`, `row_at`) são puras: o compositor usa as
//! mesmas para saber em qual linha o mouse está.

use olwm_config::Theme;
use tiny_skia::Pixmap;

use crate::text::{Style, Text};
use crate::{Color, fill_rect};

/// Altura de uma linha comum e de um separador (pontos lógicos).
pub const ROW_H: i32 = 28;
pub const SEPARATOR_H: i32 = 9;
/// Espaço em cima e embaixo, dentro da borda.
pub const PADDING: i32 = 4;
/// Largura do menu.
pub const MENU_W: i32 = 240;

const BG: Color = Color::hex(0x2B2B2B);
const BORDER: Color = Color::hex(0x767676);
const HOVER: Color = Color::hex(0x414141);
const DISABLED: Color = Color::hex(0x6D6D6D);
const SEPARATOR: Color = Color::hex(0x5A5A5A);

/// Uma linha como o desenho precisa.
pub struct MenuRow<'a> {
    pub label: &'a str,
    pub enabled: bool,
    pub separator: bool,
    pub checked: Option<bool>,
    /// Abre um submenu (seta à direita).
    pub submenu: bool,
}

/// Onde começa cada linha (y, a partir do alto do menu) e a altura dela.
pub fn row_tops(separators: &[bool]) -> Vec<(i32, i32)> {
    let mut y = PADDING;
    let mut out = Vec::new();
    for separator in separators {
        let h = if *separator { SEPARATOR_H } else { ROW_H };
        out.push((y, h));
        y += h;
    }
    out
}

/// A altura do menu inteiro.
pub fn menu_height(separators: &[bool]) -> i32 {
    let rows: i32 = row_tops(separators).iter().map(|(_, h)| h).sum();
    rows + 2 * PADDING
}

/// A linha em `y` (pontos, a partir do alto do menu), se houver.
pub fn row_at(separators: &[bool], y: i32) -> Option<usize> {
    row_tops(separators)
        .iter()
        .position(|(top, h)| y >= *top && y < top + h)
}

/// Desenha o menu (`hover`: a linha com o mouse em cima).
pub fn render_menu(
    text: &mut Text,
    theme: &Theme,
    rows: &[MenuRow],
    hover: Option<usize>,
    scale: f64,
) -> Pixmap {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let separators: Vec<bool> = rows.iter().map(|r| r.separator).collect();
    let (w, h) = (px(MENU_W), px(menu_height(&separators)));
    let mut pm = Pixmap::new(w.max(1) as u32, h.max(1) as u32).expect("menu com tamanho válido");
    fill_rect(&mut pm, 0, 0, w, h, BORDER);
    let line = px(1).max(1);
    fill_rect(&mut pm, line, line, w - 2 * line, h - 2 * line, BG);
    for (i, (row, (top, row_h))) in rows.iter().zip(row_tops(&separators)).enumerate() {
        let (y, rh) = (px(top), px(row_h));
        if row.separator {
            fill_rect(&mut pm, px(12), y + rh / 2, w - px(24), line, SEPARATOR);
            continue;
        }
        if hover == Some(i) && row.enabled {
            fill_rect(&mut pm, line, y, w - 2 * line, rh, HOVER);
        }
        let color = if row.enabled {
            theme.colors.window_text
        } else {
            DISABLED
        };
        let style = Style {
            family: &theme.font,
            size: (13.0 * scale) as f32,
            color,
        };
        let (_, th) = text.measure(row.label, &style);
        let ty = y + ((rh as f32 - th) / 2.0) as i32;
        if row.checked == Some(true) {
            text.draw(&mut pm, "\u{2713}", px(10), ty, None, &style);
        }
        text.draw(&mut pm, row.label, px(32), ty, Some((w - px(56)) as f32), &style);
        if row.submenu {
            text.draw(&mut pm, "\u{203A}", w - px(20), ty, None, &style);
        }
    }
    pm
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn medidas() {
        // Linha, separador, linha.
        let rows = [false, true, false];
        assert_eq!(row_tops(&rows), vec![(4, 28), (32, 9), (41, 28)]);
        assert_eq!(menu_height(&rows), 4 + 28 + 9 + 28 + 4);
        assert_eq!(row_at(&rows, 10), Some(0));
        assert_eq!(row_at(&rows, 35), Some(1));
        assert_eq!(row_at(&rows, 50), Some(2));
        assert_eq!(row_at(&rows, 2), None);
        assert_eq!(row_at(&rows, 200), None);
    }
}
