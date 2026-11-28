//! Ícones de pasta e de arquivo, desenhados por código no estilo flat do Windows 10
//! (pasta amarela, folha branca com a ponta dobrada). Nada copiado (decisão D8).

use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Transform};

use crate::{Color, fill_rect, sk};

/// Que ícone desenhar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileIcon {
    Folder,
    File,
}

/// Desenha o ícone no quadrado `[x, y, size]` (pixels).
pub fn draw_file_icon(pm: &mut Pixmap, icon: FileIcon, at: [i32; 3]) {
    let [x, y, size] = at;
    let s = size as f32 / 16.0;
    let (x, y) = (x as f32, y as f32);
    match icon {
        FileIcon::Folder => {
            // A aba de cima e o corpo, dois tons de amarelo (sem degradê).
            let tab = [x + 1.0 * s, y + 3.0 * s, 6.0 * s, 2.0 * s];
            let body = [x + 1.0 * s, y + 5.0 * s, 14.0 * s, 9.0 * s];
            fill_rect(
                pm,
                tab[0] as i32,
                tab[1] as i32,
                tab[2].ceil() as i32,
                tab[3].ceil() as i32,
                Color::hex(0xE8A317),
            );
            fill_rect(
                pm,
                body[0] as i32,
                body[1] as i32,
                body[2].ceil() as i32,
                body[3].ceil() as i32,
                Color::hex(0xFFC83D),
            );
        }
        FileIcon::File => {
            let mut pb = PathBuilder::new();
            pb.move_to(x + 3.0 * s, y + 1.0 * s);
            pb.line_to(x + 10.0 * s, y + 1.0 * s);
            pb.line_to(x + 13.0 * s, y + 4.0 * s);
            pb.line_to(x + 13.0 * s, y + 15.0 * s);
            pb.line_to(x + 3.0 * s, y + 15.0 * s);
            pb.close();
            let Some(page) = pb.finish() else { return };
            let mut paint = Paint {
                anti_alias: true,
                ..Paint::default()
            };
            paint.set_color(sk(Color::hex(0xF2F2F2)));
            pm.fill_path(&page, &paint, FillRule::Winding, Transform::identity(), None);
            // A ponta dobrada.
            let mut fold = PathBuilder::new();
            fold.move_to(x + 10.0 * s, y + 1.0 * s);
            fold.line_to(x + 10.0 * s, y + 4.0 * s);
            fold.line_to(x + 13.0 * s, y + 4.0 * s);
            fold.close();
            let Some(fold) = fold.finish() else { return };
            paint.set_color(sk(Color::hex(0xBFBFBF)));
            pm.fill_path(&fold, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn colors() {
        let mut pm = Pixmap::new(16, 16).unwrap();
        draw_file_icon(&mut pm, FileIcon::Folder, [0, 0, 16]);
        assert_eq!(pixel(&pm, 8, 10), Some(Color::hex(0xFFC83D)));
        let mut pm = Pixmap::new(32, 32).unwrap();
        draw_file_icon(&mut pm, FileIcon::File, [0, 0, 32]);
        assert_eq!(pixel(&pm, 12, 20), Some(Color::hex(0xF2F2F2)));
        assert_eq!(pixel(&pm, 1, 1).unwrap().a, 0);
    }
}
