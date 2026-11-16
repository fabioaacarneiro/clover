//! A lista do `Alt+Tab` (Windows 10 com os efeitos desligados: sem miniaturas
//! animadas): uma caixa com o ícone e o título de cada janela; a escolhida tem um
//! contorno branco.

use olwm_config::Theme;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use crate::text::{Style, Text};
use crate::{Color, fill_rect, stroke_rect};

/// Medidas (pontos lógicos).
pub const ITEM_W: i32 = 160;
pub const ITEM_H: i32 = 120;
pub const ICON: i32 = 48;
pub const PAD: i32 = 16;
/// Itens por linha, no máximo.
pub const COLUMNS: usize = 6;

/// Tamanho da caixa para `count` janelas.
pub fn box_size(count: usize) -> (i32, i32) {
    let columns = count.clamp(1, COLUMNS) as i32;
    let rows = count.div_ceil(COLUMNS).max(1) as i32;
    (columns * ITEM_W + 2 * PAD, rows * ITEM_H + 2 * PAD)
}

/// Retângulo `[x, y, w, h]` do item `i` dentro da caixa.
pub fn item_rect(i: usize) -> [i32; 4] {
    let col = (i % COLUMNS) as i32;
    let row = (i / COLUMNS) as i32;
    [PAD + col * ITEM_W, PAD + row * ITEM_H, ITEM_W, ITEM_H]
}

/// Uma janela da lista.
pub struct SwitchItem<'a> {
    pub icon: Option<&'a Pixmap>,
    pub title: &'a str,
}

pub fn render_switcher(
    text: &mut Text,
    theme: &Theme,
    scale: f64,
    items: &[SwitchItem],
    selected: usize,
) -> Pixmap {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let (w, h) = box_size(items.len());
    let mut pm = Pixmap::new(px(w) as u32, px(h) as u32).expect("lista com tamanho válido");
    let c = &theme.colors;
    fill_rect(&mut pm, 0, 0, px(w), px(h), c.menu);
    stroke_rect(&mut pm, 0, 0, px(w), px(h), px(1).max(1), Color::hex(0x474747));
    for (i, item) in items.iter().enumerate() {
        let [x, y, iw, ih] = item_rect(i).map(px);
        if i == selected {
            stroke_rect(
                &mut pm,
                x + px(4),
                y + px(4),
                iw - px(8),
                ih - px(8),
                px(2).max(1),
                Color::hex(0xFFFFFF),
            );
        }
        let icon_px = px(ICON);
        let (ix, iy) = (x + (iw - icon_px) / 2, y + px(18));
        match item.icon {
            Some(image) => {
                pm.draw_pixmap(
                    ix,
                    iy,
                    image.as_ref(),
                    &PixmapPaint::default(),
                    Transform::identity(),
                    None,
                );
            }
            None => {
                fill_rect(&mut pm, ix, iy, icon_px, icon_px, c.accent);
                let letter: String = item.title.chars().next().unwrap_or('?').to_uppercase().collect();
                let st = Style {
                    family: &theme.font,
                    size: icon_px as f32 * 0.55,
                    color: Color::hex(0xFFFFFF),
                };
                let (lw, lh) = text.measure(&letter, &st);
                let lx = ix + ((icon_px as f32 - lw) / 2.0) as i32;
                text.draw(
                    &mut pm,
                    &letter,
                    lx,
                    iy + ((icon_px as f32 - lh) / 2.0) as i32,
                    None,
                    &st,
                );
            }
        }
        let st = Style {
            family: &theme.font,
            size: (theme.font_size as f64 * scale) as f32,
            color: c.menu_text,
        };
        let max_w = (iw - px(20)) as f32;
        let (tw, _) = text.measure(item.title, &st);
        let tx = x + ((iw as f32 - tw.min(max_w)) / 2.0) as i32;
        text.draw(&mut pm, item.title, tx, y + px(76), Some(max_w), &st);
    }
    pm
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn sizes_and_selection() {
        assert_eq!(box_size(1), (192, 152));
        assert_eq!(box_size(3), (512, 152));
        assert_eq!(box_size(7), (992, 272));
        assert_eq!(item_rect(6), [16, 136, 160, 120]);
        let theme = Theme::default();
        let mut text = Text::new();
        let items = [
            SwitchItem {
                icon: None,
                title: "A",
            },
            SwitchItem {
                icon: None,
                title: "B",
            },
        ];
        let pm = render_switcher(&mut text, &theme, 1.0, &items, 1);
        // Contorno branco no segundo item, não no primeiro.
        let [x, y, _, _] = item_rect(1);
        assert_eq!(
            pixel(&pm, (x + 4) as u32, (y + 60) as u32),
            Some(Color::hex(0xFFFFFF))
        );
        let [x0, y0, _, _] = item_rect(0);
        assert_eq!(
            pixel(&pm, (x0 + 4) as u32, (y0 + 60) as u32),
            Some(Color::hex(0x1F1F1F))
        );
    }
}
