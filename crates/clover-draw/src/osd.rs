//! O aviso na tela (OSD) das teclas de volume e de brilho, como o do Windows 10 sem
//! efeitos visuais: um retângulo escuro no canto de cima à esquerda com o número em
//! cima, a barra vertical no meio (a parte cheia na cor de destaque) e o ícone
//! embaixo. Medidas tiradas a olho do Windows 10; nada copiado (D8).

use clover_config::Theme;

use crate::draw_list::DrawList;
use crate::indicators::{Indicator, draw_indicator};
use crate::text::{Style, Text};

/// Tamanho do retângulo, em pontos lógicos.
pub const WIDTH: i32 = 64;
pub const HEIGHT: i32 = 140;
/// Distância das bordas de cima e da esquerda da área de trabalho.
pub const MARGIN: i32 = 24;

/// O que o aviso mostra.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OsdKind {
    Volume { muted: bool },
    Brightness,
}

/// As partes do aviso, relativas ao canto do retângulo (`[x, y, w, h]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OsdLayout {
    /// Onde fica o número (o centro da linha do texto é o meio deste retângulo).
    pub number: [i32; 4],
    /// A barra vertical inteira (a parte cheia cresce de baixo para cima).
    pub bar: [i32; 4],
    /// O quadrado do ícone.
    pub icon: [i32; 4],
}

/// O arranjo do aviso em pontos lógicos.
pub fn osd_layout() -> OsdLayout {
    let bar_w = 4;
    let bar_h = 80;
    OsdLayout {
        number: [0, 6, WIDTH, 20],
        bar: [(WIDTH - bar_w) / 2, 30, bar_w, bar_h],
        icon: [(WIDTH - 20) / 2, 30 + bar_h + 6, 20, 20],
    }
}

/// Onde o aviso fica: o canto de cima à esquerda da área de trabalho `(x, y)`.
pub fn osd_position(work_area_x: i32, work_area_y: i32) -> (i32, i32) {
    (work_area_x + MARGIN, work_area_y + MARGIN)
}

/// A altura da parte cheia da barra para `percent` (0–100).
pub fn filled_height(bar_height: i32, percent: u8) -> i32 {
    (bar_height as f32 * percent.min(100) as f32 / 100.0).round() as i32
}

/// Desenha o aviso inteiro em `scale`.
pub fn render(text: &mut Text, theme: &Theme, scale: f64, kind: OsdKind, percent: u8) -> DrawList {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let colors = &theme.colors;
    let mut list = DrawList::new(px(WIDTH) as u32, px(HEIGHT) as u32);
    list.rect(0, 0, px(WIDTH), px(HEIGHT), colors.menu);
    let layout = osd_layout();

    // O número, centralizado no alto.
    let style = Style {
        family: &theme.font,
        size: (15.0 * scale) as f32,
        color: colors.menu_text,
    };
    let label = percent.min(100).to_string();
    let (text_w, text_h) = text.measure(&label, &style);
    let [nx, ny, nw, nh] = layout.number.map(px);
    let text_x = nx + (nw - text_w as i32) / 2;
    let text_y = ny + (nh - text_h as i32) / 2;
    list.text(text_x, text_y, &label, &style, None);

    // A barra: o trilho cinza e a parte cheia, de baixo para cima.
    let [bx, by, bw, bh] = layout.bar.map(px);
    list.rect(bx, by, bw, bh, colors.control_border);
    let filled = filled_height(bh, percent);
    list.rect(bx, by + bh - filled, bw, filled, colors.accent);

    // O ícone: alto-falante (com as ondas ou mudo) ou sol.
    let indicator = match kind {
        OsdKind::Volume { muted } => Indicator::Volume { percent, muted },
        OsdKind::Brightness => Indicator::Brightness,
    };
    let [ix, iy, iw, ih] = layout.icon.map(px);
    list.shape(ix, iy, iw, ih, |pm| {
        draw_indicator(pm, indicator, iw as f32 / 2.0, ih as f32 / 2.0, scale as f32)
    });
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_fits_inside() {
        let layout = osd_layout();
        for [x, y, w, h] in [layout.number, layout.bar, layout.icon] {
            assert!(x >= 0 && y >= 0 && x + w <= WIDTH && y + h <= HEIGHT);
        }
        // Número em cima, barra no meio, ícone embaixo, sem se encostarem.
        assert!(layout.number[1] + layout.number[3] < layout.bar[1]);
        assert!(layout.bar[1] + layout.bar[3] < layout.icon[1]);
        // A barra fica no meio, na largura.
        assert_eq!(layout.bar[0] * 2 + layout.bar[2], WIDTH);
    }

    #[test]
    fn position_and_fill() {
        assert_eq!(osd_position(0, 0), (24, 24));
        assert_eq!(osd_position(1920, 0), (1944, 24));
        assert_eq!(filled_height(80, 0), 0);
        assert_eq!(filled_height(80, 50), 40);
        assert_eq!(filled_height(80, 100), 80);
        assert_eq!(filled_height(80, 255), 80);
    }

    #[test]
    fn draws_the_bar_in_the_accent_color() {
        let mut text = Text::new();
        let theme = Theme::default();
        let list = render(&mut text, &theme, 1.0, OsdKind::Brightness, 50);
        let mut pixmap = crate::Pixmap::new(WIDTH as u32, HEIGHT as u32).unwrap();
        list.paint(&mut pixmap, &mut text);
        let layout = osd_layout();
        let accent = theme.colors.accent;
        let pixel = |x: i32, y: i32| {
            let p = pixmap.pixel(x as u32, y as u32).unwrap();
            (p.red(), p.green(), p.blue())
        };
        let bar_x = layout.bar[0] + 1;
        let bottom = layout.bar[1] + layout.bar[3] - 2;
        let top = layout.bar[1] + 2;
        assert_eq!(pixel(bar_x, bottom), (accent.r, accent.g, accent.b));
        assert_ne!(pixel(bar_x, top), (accent.r, accent.g, accent.b));
    }
}
