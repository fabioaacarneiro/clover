//! SGR (`CSI ... m`): os parâmetros que mudam as cores e os atributos do lápis.
//! Ex.: `ESC[1;31m` = negrito e vermelho; `ESC[38;2;255;128;0m` = laranja exato.

use crate::cell::{Color, Style};

/// Aplica uma sequência SGR ao lápis. `params` vem do parser: cada parâmetro com
/// os seus subparâmetros (`38:2::255:0:0` chega como um parâmetro só).
pub fn apply(params: &[Vec<u16>], style: &mut Style) {
    // `ESC[m` sem nada = voltar ao normal.
    if params.is_empty() {
        *style = Style::default();
        return;
    }
    let mut i = 0;
    while i < params.len() {
        let param = &params[i];
        let code = param[0];
        match code {
            0 => *style = Style::default(),
            1 => style.bold = true,
            2 => style.dim = true,
            3 => style.italic = true,
            // `4:0` desliga; `4:1`..`4:5` são formas de sublinhado (todas viram uma linha).
            4 => style.underline = param.get(1).copied().unwrap_or(1) != 0,
            7 => style.inverse = true,
            8 => style.hidden = true,
            9 => style.strikethrough = true,
            21 => style.underline = true,
            22 => {
                style.bold = false;
                style.dim = false;
            }
            23 => style.italic = false,
            24 => style.underline = false,
            27 => style.inverse = false,
            28 => style.hidden = false,
            29 => style.strikethrough = false,
            30..=37 => style.fg = Color::Indexed((code - 30) as u8),
            39 => style.fg = Color::Default,
            40..=47 => style.bg = Color::Indexed((code - 40) as u8),
            49 => style.bg = Color::Default,
            90..=97 => style.fg = Color::Indexed((code - 90 + 8) as u8),
            100..=107 => style.bg = Color::Indexed((code - 100 + 8) as u8),
            38 | 48 | 58 => {
                let (color, used) = extended_color(params, i);
                i += used;
                match (code, color) {
                    (38, Some(c)) => style.fg = c,
                    (48, Some(c)) => style.bg = c,
                    // 58 = cor do sublinhado: não usamos (o sublinhado tem a cor do texto).
                    _ => {}
                }
                continue;
            }
            _ => {}
        }
        i += 1;
    }
}

/// Lê uma cor estendida a partir de `params[i]` (que é 38, 48 ou 58). Aceita os
/// dois jeitos de escrever:
/// - com `;`: `38;5;N` e `38;2;R;G;B` (ocupa 3 ou 5 parâmetros);
/// - com `:`: `38:5:N`, `38:2:R:G:B` e `38:2::R:G:B` (um parâmetro só).
///
/// Devolve a cor e quantos parâmetros foram usados.
fn extended_color(params: &[Vec<u16>], i: usize) -> (Option<Color>, usize) {
    let param = &params[i];
    if param.len() > 1 {
        let sub = &param[1..];
        let color = match sub {
            [5, n, ..] => Some(Color::Indexed(*n as u8)),
            // Com o espaço de cor (vazio) antes: `2::R:G:B`.
            [2, _, r, g, b, ..] => Some(rgb(*r, *g, *b)),
            [2, r, g, b] => Some(rgb(*r, *g, *b)),
            _ => None,
        };
        return (color, 1);
    }
    let value = |k: usize| params.get(i + k).map(|p| p[0]);
    match value(1) {
        Some(5) => (value(2).map(|n| Color::Indexed(n as u8)), 3),
        Some(2) => match (value(2), value(3), value(4)) {
            (Some(r), Some(g), Some(b)) => (Some(rgb(r, g, b)), 5),
            _ => (None, params.len() - i),
        },
        _ => (None, 1),
    }
}

fn rgb(r: u16, g: u16, b: u16) -> Color {
    Color::Rgb(r.min(255) as u8, g.min(255) as u8, b.min(255) as u8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sgr(params: &[&[u16]]) -> Style {
        let params: Vec<Vec<u16>> = params.iter().map(|p| p.to_vec()).collect();
        let mut style = Style::default();
        apply(&params, &mut style);
        style
    }

    #[test]
    fn atributos_e_cores_basicas() {
        let s = sgr(&[&[1], &[31], &[44]]);
        assert!(s.bold);
        assert_eq!(s.fg, Color::Indexed(1));
        assert_eq!(s.bg, Color::Indexed(4));
        assert_eq!(sgr(&[&[92]]).fg, Color::Indexed(10));
        assert_eq!(sgr(&[&[1], &[0]]), Style::default());
        assert_eq!(sgr(&[]), Style::default());
    }

    #[test]
    fn cores_estendidas_com_ponto_e_virgula_e_dois_pontos() {
        assert_eq!(sgr(&[&[38], &[5], &[208]]).fg, Color::Indexed(208));
        assert_eq!(sgr(&[&[48], &[2], &[1], &[2], &[3]]).bg, Color::Rgb(1, 2, 3));
        assert_eq!(sgr(&[&[38, 2, 0, 255, 0, 0]]).fg, Color::Rgb(255, 0, 0));
        assert_eq!(sgr(&[&[38, 2, 9, 8, 7]]).fg, Color::Rgb(9, 8, 7));
        assert_eq!(sgr(&[&[38, 5, 1]]).fg, Color::Indexed(1));
        // Depois da cor, os outros parâmetros continuam valendo.
        let s = sgr(&[&[38], &[2], &[1], &[2], &[3], &[1]]);
        assert!(s.bold);
    }

    #[test]
    fn sublinhado_curvo_do_nvim() {
        assert!(sgr(&[&[4, 3]]).underline);
        assert!(!sgr(&[&[4], &[4, 0]]).underline);
    }
}
