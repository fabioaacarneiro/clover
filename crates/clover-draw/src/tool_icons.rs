//! Os ícones das barras de ferramentas (gerenciador de arquivos), desenhados por
//! código com traços finos, como os botões das janelas (nada copiado: decisão D8).
//!
//! Cada ícone é um desenho numa grade de 16×16 pontos (coordenadas inteiras = meio
//! do pixel, para os traços de 1 ponto saírem nítidos); `draw_tool_icon` aumenta
//! para o tamanho pedido.

use tiny_skia::{LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform};

use crate::{Color, sk};

/// Os ícones disponíveis (os botões da barra principal do Explorer++).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolIcon {
    Back,
    Forward,
    Up,
    /// Mostrar/esconder a árvore de pastas.
    Folders,
    Cut,
    Copy,
    Paste,
    Delete,
    DeletePermanently,
    Properties,
    Search,
    NewFolder,
    CopyTo,
    MoveTo,
    Views,
    Terminal,
    Refresh,
    AddBookmark,
    Bookmarks,
    NewTab,
    /// A setinha "▾" dos botões com lista (voltar, avançar, modos de visão).
    DropDown,
    /// O "ir" ao lado da barra de endereço.
    Go,
    /// Recorte de tela: retângulo, janela e tela inteira (barra do Win+Shift+S).
    SnipRect,
    SnipWindow,
    SnipFullscreen,
}

/// Desenha o ícone com o canto em `(x, y)` (pixels) e `size` pixels de lado.
pub fn draw_tool_icon(pm: &mut Pixmap, icon: ToolIcon, x: f32, y: f32, size: f32, color: Color) {
    stroke_paths(pm, &icon_paths(icon), x, y, size, color);
}

/// Desenha traços feitos na grade de 16×16 com o canto em `(x, y)` e `size` pixels
/// de lado (usado também por `settings_icons`).
pub(crate) fn stroke_paths(pm: &mut Pixmap, paths: &[Path], x: f32, y: f32, size: f32, color: Color) {
    let scale = size / 16.0;
    // Cada unidade da grade vira `scale` pixels; o +0,5 põe as coordenadas inteiras
    // no meio dos pixels.
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, x + 0.5 * scale, y + 0.5 * scale);
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(sk(color));
    let stroke = Stroke {
        width: 1.0,
        line_cap: LineCap::Square,
        line_join: LineJoin::Miter,
        ..Stroke::default()
    };
    for path in paths {
        pm.stroke_path(path, &paint, &stroke, transform, None);
    }
}

/// Os traços de um ícone, na grade de 16×16.
pub fn icon_paths(icon: ToolIcon) -> Vec<Path> {
    let mut shapes = Shapes::default();
    match icon {
        ToolIcon::Back => {
            shapes.line(&[(2.0, 7.0), (13.0, 7.0)]);
            shapes.line(&[(6.0, 3.0), (2.0, 7.0), (6.0, 11.0)]);
        }
        ToolIcon::Forward => {
            shapes.line(&[(2.0, 7.0), (13.0, 7.0)]);
            shapes.line(&[(9.0, 3.0), (13.0, 7.0), (9.0, 11.0)]);
        }
        ToolIcon::Up => {
            shapes.line(&[(7.0, 2.0), (7.0, 13.0)]);
            shapes.line(&[(3.0, 6.0), (7.0, 2.0), (11.0, 6.0)]);
        }
        ToolIcon::Folders => {
            shapes.rect(1.0, 2.0, 13.0, 11.0);
            shapes.line(&[(5.0, 2.0), (5.0, 13.0)]);
            shapes.line(&[(2.0, 5.0), (4.0, 5.0)]);
            shapes.line(&[(2.0, 7.0), (4.0, 7.0)]);
        }
        ToolIcon::Cut => {
            shapes.circle(4.0, 11.0, 2.0);
            shapes.circle(10.0, 11.0, 2.0);
            shapes.line(&[(5.0, 9.0), (10.0, 1.0)]);
            shapes.line(&[(9.0, 9.0), (4.0, 1.0)]);
        }
        ToolIcon::Copy => {
            shapes.rect(5.0, 4.0, 8.0, 10.0);
            shapes.line(&[(3.0, 11.0), (3.0, 2.0), (10.0, 2.0)]);
        }
        ToolIcon::Paste => {
            shapes.rect(2.0, 2.0, 10.0, 12.0);
            shapes.rect(5.0, 1.0, 4.0, 2.0);
            shapes.line(&[(4.0, 7.0), (10.0, 7.0)]);
            shapes.line(&[(4.0, 10.0), (10.0, 10.0)]);
        }
        ToolIcon::Delete => {
            shapes.line(&[(3.0, 3.0), (12.0, 12.0)]);
            shapes.line(&[(12.0, 3.0), (3.0, 12.0)]);
        }
        ToolIcon::DeletePermanently => {
            shapes.line(&[(3.0, 2.0), (11.0, 10.0)]);
            shapes.line(&[(11.0, 2.0), (3.0, 10.0)]);
            shapes.line(&[(2.0, 13.0), (12.0, 13.0)]);
        }
        ToolIcon::Properties => {
            shapes.rect(2.0, 1.0, 10.0, 13.0);
            shapes.line(&[(4.0, 4.0), (10.0, 4.0)]);
            shapes.line(&[(4.0, 7.0), (10.0, 7.0)]);
            shapes.line(&[(4.0, 10.0), (8.0, 10.0)]);
        }
        ToolIcon::Search => {
            shapes.circle(6.0, 6.0, 4.0);
            shapes.line(&[(9.0, 9.0), (13.0, 13.0)]);
        }
        ToolIcon::NewFolder => {
            shapes.folder(1.0, 4.0, 10.0, 9.0);
            shapes.line(&[(13.0, 1.0), (13.0, 6.0)]);
            shapes.line(&[(11.0, 3.0), (15.0, 3.0)]);
        }
        ToolIcon::CopyTo => {
            shapes.rect(1.0, 2.0, 7.0, 10.0);
            shapes.line(&[(8.0, 9.0), (14.0, 9.0)]);
            shapes.line(&[(11.0, 6.0), (14.0, 9.0), (11.0, 12.0)]);
        }
        ToolIcon::MoveTo => {
            shapes.folder(1.0, 2.0, 9.0, 8.0);
            shapes.line(&[(7.0, 12.0), (14.0, 12.0)]);
            shapes.line(&[(11.0, 9.0), (14.0, 12.0), (11.0, 15.0)]);
        }
        ToolIcon::Views => {
            shapes.rect(1.0, 1.0, 5.0, 5.0);
            shapes.rect(8.0, 1.0, 5.0, 5.0);
            shapes.rect(1.0, 8.0, 5.0, 5.0);
            shapes.rect(8.0, 8.0, 5.0, 5.0);
        }
        ToolIcon::Terminal => {
            shapes.rect(1.0, 2.0, 13.0, 11.0);
            shapes.line(&[(4.0, 5.0), (6.0, 7.0), (4.0, 9.0)]);
            shapes.line(&[(8.0, 10.0), (11.0, 10.0)]);
        }
        ToolIcon::Refresh => {
            shapes.arc(7.0, 7.5, 5.0, 40.0, 330.0);
            shapes.line(&[(12.0, 1.0), (12.0, 5.0), (8.0, 5.0)]);
        }
        ToolIcon::AddBookmark => {
            shapes.star(7.0, 7.5, 6.5, 2.7);
        }
        ToolIcon::Bookmarks => {
            shapes.star(5.0, 5.5, 4.5, 1.9);
            shapes.line(&[(9.0, 10.0), (14.0, 10.0)]);
            shapes.line(&[(9.0, 13.0), (14.0, 13.0)]);
            shapes.line(&[(1.0, 13.0), (6.0, 13.0)]);
        }
        ToolIcon::NewTab => {
            shapes.line(&[
                (1.0, 13.0),
                (1.0, 2.0),
                (7.0, 2.0),
                (8.0, 4.0),
                (14.0, 4.0),
                (14.0, 13.0),
                (1.0, 13.0),
            ]);
            shapes.line(&[(7.5, 6.0), (7.5, 11.0)]);
            shapes.line(&[(5.0, 8.5), (10.0, 8.5)]);
        }
        ToolIcon::DropDown => {
            shapes.line(&[(4.0, 6.0), (7.5, 9.5), (11.0, 6.0)]);
        }
        ToolIcon::Go => {
            shapes.line(&[(2.0, 7.0), (12.0, 7.0)]);
            shapes.line(&[(8.0, 3.0), (12.0, 7.0), (8.0, 11.0)]);
        }
        ToolIcon::SnipRect => {
            // Um retângulo com os cantos marcados (a área escolhida).
            shapes.rect(3.0, 4.0, 9.0, 7.0);
            shapes.line(&[(0.0, 2.0), (0.0, 0.0), (2.0, 0.0)]);
            shapes.line(&[(13.0, 0.0), (15.0, 0.0), (15.0, 2.0)]);
            shapes.line(&[(0.0, 13.0), (0.0, 15.0), (2.0, 15.0)]);
            shapes.line(&[(13.0, 15.0), (15.0, 15.0), (15.0, 13.0)]);
        }
        ToolIcon::SnipWindow => {
            // Uma janela: contorno e a linha da barra de título.
            shapes.rect(1.0, 2.0, 13.0, 11.0);
            shapes.line(&[(1.0, 5.0), (14.0, 5.0)]);
        }
        ToolIcon::SnipFullscreen => {
            // Uma tela com o pé, como um monitor.
            shapes.rect(1.0, 2.0, 13.0, 9.0);
            shapes.line(&[(7.0, 11.0), (7.0, 13.0)]);
            shapes.line(&[(4.0, 14.0), (11.0, 14.0)]);
        }
    }
    shapes.paths
}

/// Junta os traços de um ícone (usado também por `settings_icons`).
#[derive(Default)]
pub(crate) struct Shapes {
    pub(crate) paths: Vec<Path>,
}

impl Shapes {
    /// Linha passando pelos pontos, na ordem.
    pub(crate) fn line(&mut self, points: &[(f32, f32)]) {
        let mut path = PathBuilder::new();
        for (i, (x, y)) in points.iter().enumerate() {
            if i == 0 {
                path.move_to(*x, *y);
            } else {
                path.line_to(*x, *y);
            }
        }
        self.paths.extend(path.finish());
    }

    /// Contorno de retângulo com o canto em (x, y).
    pub(crate) fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.line(&[(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)]);
    }

    pub(crate) fn circle(&mut self, cx: f32, cy: f32, radius: f32) {
        self.paths.extend(PathBuilder::from_circle(cx, cy, radius));
    }

    /// Contorno de pasta: a aba em cima à esquerda e o corpo.
    pub(crate) fn folder(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.line(&[
            (x, y + h),
            (x, y),
            (x + w * 0.4, y),
            (x + w * 0.5, y + 1.5),
            (x + w, y + 1.5),
            (x + w, y + h),
            (x, y + h),
        ]);
    }

    /// Arco de círculo de `from` a `to` graus (0 = direita, sentido horário na tela).
    pub(crate) fn arc(&mut self, cx: f32, cy: f32, radius: f32, from: f32, to: f32) {
        let steps = 24;
        let points: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let degrees = from + (to - from) * i as f32 / steps as f32;
                let angle = degrees.to_radians();
                (cx + radius * angle.cos(), cy - radius * angle.sin())
            })
            .collect();
        self.line(&points);
    }

    /// Estrela de cinco pontas (contorno), com as pontas a `outer` do centro e os
    /// cantos de dentro a `inner`.
    pub(crate) fn star(&mut self, cx: f32, cy: f32, outer: f32, inner: f32) {
        let mut points = Vec::new();
        for i in 0..=10 {
            let radius = if i % 2 == 0 { outer } else { inner };
            // Começa na ponta de cima e anda 36° por vez.
            let angle = (-90.0 + 36.0 * i as f32).to_radians();
            points.push((cx + radius * angle.cos(), cy + radius * angle.sin()));
        }
        self.line(&points);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    const ALL: [ToolIcon; 25] = [
        ToolIcon::Back,
        ToolIcon::Forward,
        ToolIcon::Up,
        ToolIcon::Folders,
        ToolIcon::Cut,
        ToolIcon::Copy,
        ToolIcon::Paste,
        ToolIcon::Delete,
        ToolIcon::DeletePermanently,
        ToolIcon::Properties,
        ToolIcon::Search,
        ToolIcon::NewFolder,
        ToolIcon::CopyTo,
        ToolIcon::MoveTo,
        ToolIcon::Views,
        ToolIcon::Terminal,
        ToolIcon::Refresh,
        ToolIcon::AddBookmark,
        ToolIcon::Bookmarks,
        ToolIcon::NewTab,
        ToolIcon::DropDown,
        ToolIcon::Go,
        ToolIcon::SnipRect,
        ToolIcon::SnipWindow,
        ToolIcon::SnipFullscreen,
    ];

    #[test]
    fn todos_desenham_algo_dentro_da_grade() {
        for icon in ALL {
            let mut pm = Pixmap::new(16, 16).unwrap();
            draw_tool_icon(&mut pm, icon, 0.0, 0.0, 16.0, Color::hex(0xFFFFFF));
            let painted = pm.pixels().iter().filter(|p| p.alpha() > 0).count();
            assert!(painted > 4, "{icon:?} não desenhou nada");
        }
    }

    #[test]
    fn traco_reto_fica_nitido() {
        // A linha do "voltar" (y = 7) cai inteira na linha 7 de pixels, opaca.
        let mut pm = Pixmap::new(16, 16).unwrap();
        draw_tool_icon(&mut pm, ToolIcon::Back, 0.0, 0.0, 16.0, Color::hex(0xFFFFFF));
        assert_eq!(pixel(&pm, 10, 7), Some(Color::hex(0xFFFFFF)));
        assert_eq!(pixel(&pm, 10, 6).unwrap().a, 0);
        // Em escala 2, a mesma linha ocupa duas linhas de pixels (14 e 15).
        let mut pm = Pixmap::new(32, 32).unwrap();
        draw_tool_icon(&mut pm, ToolIcon::Back, 0.0, 0.0, 32.0, Color::hex(0xFFFFFF));
        assert_eq!(pixel(&pm, 20, 14), Some(Color::hex(0xFFFFFF)));
        assert_eq!(pixel(&pm, 20, 15), Some(Color::hex(0xFFFFFF)));
        assert_eq!(pixel(&pm, 20, 13).unwrap().a, 0);
    }
}
