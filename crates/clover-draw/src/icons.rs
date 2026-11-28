//! Ícones dos botões da barra de título, desenhados por código com traços de 1 px
//! na forma dos do Windows 10 (nada copiado: só a geometria — decisão D8).

use tiny_skia::{LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::{Color, fill_rect, sk, stroke_rect};

/// Qual botão da barra de título.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Caption {
    Minimize,
    Maximize,
    Restore,
    Close,
}

/// Tamanho do desenho do ícone (10 px na escala 1, como no Windows 10).
pub fn glyph_size(scale: f64) -> i32 {
    (10.0 * scale).round().max(6.0) as i32
}

/// Desenha o ícone centrado na caixa `[x, y, w, h]` (pixels).
pub fn draw_caption(pm: &mut Pixmap, icon: Caption, area: [i32; 4], scale: f64, c: Color) {
    let [x, y, w, h] = area;
    let g = glyph_size(scale);
    let t = scale.round().max(1.0) as i32;
    let gx = x + (w - g) / 2;
    let gy = y + (h - g) / 2;
    match icon {
        // Traço horizontal no meio.
        Caption::Minimize => fill_rect(pm, gx, gy + g / 2, g, t, c),
        // Quadrado vazado.
        Caption::Maximize => stroke_rect(pm, gx, gy, g, g, t, c),
        // Dois quadrados: o da frente embaixo à esquerda, o de trás só com o topo e a direita.
        Caption::Restore => {
            let off = (2.0 * scale).round().max(2.0) as i32;
            let s = g - off;
            stroke_rect(pm, gx, gy + off, s, s, t, c);
            fill_rect(pm, gx + off, gy, s, t, c);
            fill_rect(pm, gx + g - t, gy, t, s, c);
        }
        // X com as diagonais suavizadas.
        Caption::Close => {
            let (x0, y0, x1, y1) = (gx as f32, gy as f32, (gx + g) as f32, (gy + g) as f32);
            let mut pb = PathBuilder::new();
            pb.move_to(x0, y0);
            pb.line_to(x1, y1);
            pb.move_to(x1, y0);
            pb.line_to(x0, y1);
            let Some(path) = pb.finish() else { return };
            let mut paint = Paint::default();
            paint.set_color(sk(c));
            paint.anti_alias = true;
            let stroke = Stroke {
                width: t as f32,
                line_cap: LineCap::Butt,
                ..Stroke::default()
            };
            pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    fn white_pixels(pm: &Pixmap) -> usize {
        pm.pixels().iter().filter(|p| p.alpha() > 128).count()
    }

    #[test]
    fn shapes() {
        let white = Color::hex(0xFFFFFF);
        let mut pm = Pixmap::new(46, 30).unwrap();
        draw_caption(&mut pm, Caption::Minimize, [0, 0, 46, 30], 1.0, white);
        // Linha de 10 px, 1 px de altura.
        assert_eq!(white_pixels(&pm), 10);

        let mut pm = Pixmap::new(46, 30).unwrap();
        draw_caption(&mut pm, Caption::Maximize, [0, 0, 46, 30], 1.0, white);
        // Contorno 10×10: 36 pixels, miolo vazio.
        assert_eq!(white_pixels(&pm), 36);
        assert_eq!(pixel(&pm, 23, 15).unwrap().a, 0);

        let mut pm = Pixmap::new(46, 30).unwrap();
        draw_caption(&mut pm, Caption::Close, [0, 0, 46, 30], 1.0, white);
        assert!(white_pixels(&pm) >= 14, "{}", white_pixels(&pm));

        let mut pm = Pixmap::new(46, 30).unwrap();
        draw_caption(&mut pm, Caption::Restore, [0, 0, 46, 30], 1.0, white);
        assert!(white_pixels(&pm) > 30);
    }

    #[test]
    fn scales() {
        assert_eq!(glyph_size(1.0), 10);
        assert_eq!(glyph_size(2.0), 20);
        assert_eq!(glyph_size(1.5), 15);
    }
}
