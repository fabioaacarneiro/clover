//! A seta do mouse, desenhada por código: branca com contorno preto, no formato da
//! seta clássica (nada copiado do Windows — decisão D8).

use tiny_skia::{FillRule, LineJoin, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::{Color, sk};

/// Pontos da seta numa grade de 12×19 (ponta em 0,0).
const ARROW: [(f32, f32); 7] = [
    (0.0, 0.0),
    (0.0, 16.0),
    (4.0, 12.5),
    (7.0, 18.5),
    (9.5, 17.5),
    (6.5, 11.5),
    (11.5, 11.5),
];

/// Folga em volta do desenho (para o contorno não ser cortado).
const PAD: f32 = 1.0;

/// A seta na escala dada e o ponto quente (a ponta), em pixels.
pub fn arrow(scale: f64) -> (Pixmap, (i32, i32)) {
    let s = scale as f32;
    let w = ((12.0 + 2.0 * PAD) * s).ceil() as u32;
    let h = ((19.0 + 2.0 * PAD) * s).ceil() as u32;
    let mut pm = Pixmap::new(w, h).expect("seta com tamanho válido");

    let mut pb = PathBuilder::new();
    for (i, (x, y)) in ARROW.iter().enumerate() {
        let (x, y) = ((x + PAD) * s, (y + PAD) * s);
        if i == 0 {
            pb.move_to(x, y)
        } else {
            pb.line_to(x, y)
        }
    }
    pb.close();
    let Some(path) = pb.finish() else {
        return (pm, (0, 0));
    };

    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(sk(Color::hex(0xFFFFFF)));
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    paint.set_color(sk(Color::hex(0x000000)));
    let stroke = Stroke {
        width: s.max(1.0),
        line_join: LineJoin::Miter,
        ..Stroke::default()
    };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);

    let hotspot = ((PAD * s).round() as i32, (PAD * s).round() as i32);
    (pm, hotspot)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn arrow_shape() {
        let (pm, hot) = arrow(1.0);
        assert_eq!((pm.width(), pm.height()), (14, 21));
        assert_eq!(hot, (1, 1));
        // Miolo branco, fora da seta transparente.
        assert_eq!(pixel(&pm, 3, 8).map(|c| (c.r, c.a)), Some((255, 255)));
        assert_eq!(pixel(&pm, 12, 3).unwrap().a, 0);
        let (pm2, hot2) = arrow(2.0);
        assert_eq!((pm2.width(), hot2), (28, (2, 2)));
    }
}
