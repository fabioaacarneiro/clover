//! Caracteres de moldura (`─│┌┼═║`), blocos (`█▄▌░`) e as setas do powerline
//! desenhados por código, do tamanho exato da célula. Pela fonte eles quase nunca
//! encostam uns nos outros (sobra um fio entre as linhas), e as divisões do nvim,
//! o `tree` e as barras de status ficariam picotadas.
//!
//! Cada caractere vira uma máscara de cobertura (como as letras da fonte), que a
//! janela pinta com a cor do texto. Visual flat: os cantos arredondados (`╭`) saem
//! retos, como o resto do clover.

use clover_draw::text::GlyphMask;

/// Espessura de um braço de linha.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Weight {
    None,
    Light,
    Heavy,
    Double,
}

/// Os quatro braços de um caractere de moldura: cima, direita, baixo, esquerda.
type Arms = [Weight; 4];

/// Os braços dos caracteres de moldura mais usados.
fn arms(c: char) -> Option<Arms> {
    use Weight::{Double as D, Heavy as H, Light as L, None as N};
    let arms = match c {
        // Finas (e as tracejadas, desenhadas cheias).
        '─' | '┄' | '┈' | '╌' => [N, L, N, L],
        '│' | '┆' | '┊' | '╎' => [L, N, L, N],
        '┌' | '╭' => [N, L, L, N],
        '┐' | '╮' => [N, N, L, L],
        '└' | '╰' => [L, L, N, N],
        '┘' | '╯' => [L, N, N, L],
        '├' => [L, L, L, N],
        '┤' => [L, N, L, L],
        '┬' => [N, L, L, L],
        '┴' => [L, L, N, L],
        '┼' => [L, L, L, L],
        '╴' => [N, N, N, L],
        '╵' => [L, N, N, N],
        '╶' => [N, L, N, N],
        '╷' => [N, N, L, N],
        // Grossas.
        '━' | '┅' | '┉' | '╍' => [N, H, N, H],
        '┃' | '┇' | '┋' | '╏' => [H, N, H, N],
        '┏' => [N, H, H, N],
        '┓' => [N, N, H, H],
        '┗' => [H, H, N, N],
        '┛' => [H, N, N, H],
        '┣' => [H, H, H, N],
        '┫' => [H, N, H, H],
        '┳' => [N, H, H, H],
        '┻' => [H, H, N, H],
        '╋' => [H, H, H, H],
        // Duplas.
        '═' => [N, D, N, D],
        '║' => [D, N, D, N],
        '╔' => [N, D, D, N],
        '╗' => [N, N, D, D],
        '╚' => [D, D, N, N],
        '╝' => [D, N, N, D],
        '╠' => [D, D, D, N],
        '╣' => [D, N, D, D],
        '╦' => [N, D, D, D],
        '╩' => [D, D, N, D],
        '╬' => [D, D, D, D],
        _ => return None,
    };
    Some(arms)
}

/// Uma máscara vazia do tamanho da célula, para ir pintando.
struct Canvas {
    width: usize,
    height: usize,
    coverage: Vec<u8>,
}

impl Canvas {
    fn new(width: usize, height: usize) -> Canvas {
        Canvas {
            width,
            height,
            coverage: vec![0; width * height],
        }
    }

    /// Pinta o retângulo `[x0, x1) × [y0, y1)` com a cobertura `value`.
    fn fill(&mut self, x0: usize, y0: usize, x1: usize, y1: usize, value: u8) {
        for y in y0..y1.min(self.height) {
            for x in x0..x1.min(self.width) {
                let i = y * self.width + x;
                self.coverage[i] = self.coverage[i].max(value);
            }
        }
    }

    fn into_mask(self) -> GlyphMask {
        GlyphMask {
            left: 0,
            top: 0,
            width: self.width,
            height: self.height,
            coverage: self.coverage,
        }
    }
}

/// O desenho de `c` numa célula de `width × height` pixels, ou `None` se ele não é
/// um dos caracteres desenhados aqui (aí vale a fonte).
pub fn mask(c: char, width: usize, height: usize) -> Option<GlyphMask> {
    if width == 0 || height == 0 {
        return None;
    }
    // Espessura da linha fina: 1 pixel em fontes pequenas, mais nas grandes.
    let light = (height / 16).max(1);
    let mut canvas = Canvas::new(width, height);
    if let Some(arms) = arms(c) {
        draw_arms(&mut canvas, arms, light);
    } else if !draw_block(&mut canvas, c) && !draw_powerline(&mut canvas, c, light) {
        return None;
    }
    Some(canvas.into_mask())
}

/// Desenha os braços a partir do centro da célula até as bordas.
fn draw_arms(canvas: &mut Canvas, arms: Arms, light: usize) {
    let (w, h) = (canvas.width, canvas.height);
    let (cx, cy) = (w / 2, h / 2);
    for (side, weight) in arms.iter().enumerate() {
        // As linhas paralelas do braço: deslocamento do centro e espessura.
        let strokes: Vec<(isize, usize)> = match weight {
            Weight::None => continue,
            Weight::Light => vec![(0, light)],
            Weight::Heavy => vec![(0, light * 2 + 1)],
            Weight::Double => {
                let gap = (light + 1) as isize;
                vec![(-gap, light), (gap, light)]
            }
        };
        for (offset, thickness) in strokes {
            let half = thickness / 2;
            // Vertical (cima/baixo): coluna centrada em `cx + offset`.
            let x0 = (cx as isize + offset - half as isize).max(0) as usize;
            let y0 = (cy as isize + offset - half as isize).max(0) as usize;
            match side {
                0 => canvas.fill(x0, 0, x0 + thickness, cy + half + 1, 255),
                2 => canvas.fill(x0, cy.saturating_sub(half), x0 + thickness, h, 255),
                1 => canvas.fill(cx.saturating_sub(half), y0, w, y0 + thickness, 255),
                _ => canvas.fill(0, y0, cx + half + 1, y0 + thickness, 255),
            }
        }
    }
}

/// Blocos e sombreados (`█▀▄▌▐░▒▓` e os oitavos `▁▂▃...`). Devolve se desenhou.
fn draw_block(canvas: &mut Canvas, c: char) -> bool {
    let (w, h) = (canvas.width, canvas.height);
    // `n` oitavos de uma medida, arredondado.
    let eighths = |total: usize, n: usize| (total * n + 4) / 8;
    match c {
        '█' => canvas.fill(0, 0, w, h, 255),
        '▀' => canvas.fill(0, 0, w, h / 2, 255),
        '▔' => canvas.fill(0, 0, w, eighths(h, 1).max(1), 255),
        '▐' => canvas.fill(w / 2, 0, w, h, 255),
        '▕' => canvas.fill(w - eighths(w, 1).max(1), 0, w, h, 255),
        // ▁▂▃▄▅▆▇: de baixo para cima, 1 a 7 oitavos.
        '\u{2581}'..='\u{2587}' => {
            let n = c as usize - 0x2580;
            canvas.fill(0, h - eighths(h, n), w, h, 255);
        }
        // ▉▊▋▌▍▎▏: da esquerda, 7 a 1 oitavos.
        '\u{2589}'..='\u{258F}' => {
            let n = 8 - (c as usize - 0x2588);
            canvas.fill(0, 0, eighths(w, n), h, 255);
        }
        // Sombreados: cor do texto misturada com o fundo, por igual (sem pontilhado).
        '░' => canvas.fill(0, 0, w, h, 64),
        '▒' => canvas.fill(0, 0, w, h, 128),
        '▓' => canvas.fill(0, 0, w, h, 192),
        _ => return false,
    }
    true
}

/// As setas do powerline (área de uso privado das Nerd Fonts): cheias `` ``
/// e finas `` ``. Devolve se desenhou.
fn draw_powerline(canvas: &mut Canvas, c: char, light: usize) -> bool {
    let (w, h) = (canvas.width, canvas.height);
    let points_right = match c {
        '\u{E0B0}' | '\u{E0B1}' => true,
        '\u{E0B2}' | '\u{E0B3}' => false,
        _ => return false,
    };
    let solid = matches!(c, '\u{E0B0}' | '\u{E0B2}');
    let half = h as f32 / 2.0;
    for y in 0..h {
        // Largura do triângulo nesta linha: cheia no meio, zero nas pontas.
        let middle = y as f32 + 0.5;
        let reach = w as f32 * (1.0 - (middle - half).abs() / half);
        for x in 0..w {
            // Distância do pixel até a borda inclinada (medida na horizontal).
            let from_base = if points_right {
                x as f32 + 0.5
            } else {
                w as f32 - x as f32 - 0.5
            };
            let inside = (reach - from_base + 0.5).clamp(0.0, 1.0);
            let value = if solid {
                inside
            } else {
                // Só a borda: uma faixa de `light` pixels junto da inclinação.
                let band = (reach - from_base).abs();
                (light as f32 + 0.5 - band).clamp(0.0, 1.0)
            };
            let i = y * w + x;
            canvas.coverage[i] = canvas.coverage[i].max((value * 255.0) as u8);
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(mask: &GlyphMask, x: usize, y: usize) -> u8 {
        mask.coverage[y * mask.width + x]
    }

    #[test]
    fn linhas_vao_de_borda_a_borda() {
        let m = mask('─', 9, 18).unwrap();
        assert_eq!(at(&m, 0, 9), 255);
        assert_eq!(at(&m, 8, 9), 255);
        assert_eq!(at(&m, 4, 0), 0);
        let m = mask('│', 9, 18).unwrap();
        assert_eq!(at(&m, 4, 0), 255);
        assert_eq!(at(&m, 4, 17), 255);
        assert_eq!(at(&m, 0, 9), 0);
    }

    #[test]
    fn cantos_e_cruzamentos() {
        let m = mask('┌', 9, 18).unwrap();
        assert_eq!(at(&m, 8, 9), 255); // braço da direita
        assert_eq!(at(&m, 4, 17), 255); // braço de baixo
        assert_eq!(at(&m, 0, 9), 0); // sem braço à esquerda
        assert_eq!(at(&m, 4, 0), 0); // sem braço em cima
        let m = mask('┼', 9, 18).unwrap();
        assert!(
            [at(&m, 0, 9), at(&m, 8, 9), at(&m, 4, 0), at(&m, 4, 17)]
                .iter()
                .all(|&v| v == 255)
        );
        // Arredondado sai reto, como o fino.
        assert_eq!(
            mask('╭', 9, 18).unwrap().coverage,
            mask('┌', 9, 18).unwrap().coverage
        );
    }

    #[test]
    fn dupla_tem_duas_linhas() {
        let m = mask('═', 9, 18).unwrap();
        assert_eq!(at(&m, 4, 9), 0); // o meio fica vazio
        assert_eq!(at(&m, 4, 7), 255);
        assert_eq!(at(&m, 4, 11), 255);
    }

    #[test]
    fn blocos() {
        let m = mask('█', 9, 18).unwrap();
        assert!(m.coverage.iter().all(|&v| v == 255));
        let m = mask('▄', 9, 18).unwrap();
        assert_eq!(at(&m, 4, 8), 0);
        assert_eq!(at(&m, 4, 9), 255);
        let m = mask('▌', 8, 16).unwrap();
        assert_eq!(at(&m, 3, 5), 255);
        assert_eq!(at(&m, 4, 5), 0);
        assert_eq!(at(&mask('▒', 8, 16).unwrap(), 0, 0), 128);
    }

    #[test]
    fn setas_do_powerline() {
        let m = mask('\u{E0B0}', 9, 18).unwrap();
        assert_eq!(at(&m, 0, 9), 255); // a base (esquerda) é cheia
        assert_eq!(at(&m, 8, 0), 0); // a ponta de cima à direita é vazia
        let m = mask('\u{E0B2}', 9, 18).unwrap();
        assert_eq!(at(&m, 8, 9), 255);
        assert_eq!(at(&m, 0, 0), 0);
    }

    #[test]
    fn letras_ficam_com_a_fonte() {
        assert!(mask('a', 9, 18).is_none());
        assert!(mask('\u{F121}', 9, 18).is_none()); // ícone da Nerd Font: a fonte desenha
    }
}
