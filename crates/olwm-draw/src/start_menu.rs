//! Desenho do menu Iniciar (Windows 10 sem transparência). O compositor diz onde
//! fica cada item (`Placed`); aqui só se pinta, na ordem da lista.

use olwm_config::Theme;
use tiny_skia::{LineCap, Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use crate::text::{Style, Text};
use crate::{Color, fill_rect, sk, stroke_rect};

/// Ícones da coluna da esquerda, desenhados por código.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    User,
    Folder,
    Picture,
    Gear,
    Power,
}

/// Um item do menu.
pub enum MenuItem<'a> {
    /// Botão da coluna da esquerda.
    StripButton { glyph: Glyph, hover: bool },
    /// A linha de busca (`text` vazio mostra o convite para digitar).
    Search { text: &'a str },
    /// A letra de um grupo da lista.
    Header { letter: char },
    /// Um app da lista.
    AppRow {
        icon: Option<&'a Pixmap>,
        name: &'a str,
        highlight: bool,
    },
    /// Um app fixado (bloco).
    Tile {
        icon: Option<&'a Pixmap>,
        name: &'a str,
        hover: bool,
    },
    /// Fundo da caixinha de energia.
    PowerBox,
    /// Uma opção de energia.
    PowerRow { label: &'a str, hover: bool },
}

/// Um item no retângulo `[x, y, w, h]` (pontos lógicos, relativos ao menu).
pub struct Placed<'a> {
    pub rect: [i32; 4],
    pub item: MenuItem<'a>,
}

/// Tamanho dos ícones da lista e dos blocos (pontos lógicos).
pub const ROW_ICON: i32 = 24;
pub const TILE_ICON: i32 = 48;

pub fn render_start_menu(
    text: &mut Text,
    theme: &Theme,
    size: (i32, i32),
    scale: f64,
    items: &[Placed],
) -> Pixmap {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let (w, h) = (px(size.0).max(1), px(size.1).max(1));
    let mut pm = Pixmap::new(w as u32, h as u32).expect("menu com tamanho válido");
    let c = &theme.colors;
    fill_rect(&mut pm, 0, 0, w, h, c.menu);
    let style = |size: f32, color: Color| Style {
        family: &theme.font,
        size: size * scale as f32,
        color,
    };
    for placed in items {
        let [x, y, rw, rh] = placed.rect;
        let (x, y, rw, rh) = (px(x), px(y), px(x + rw) - px(x), px(y + rh) - px(y));
        match &placed.item {
            MenuItem::StripButton { glyph, hover } => {
                if *hover {
                    fill_rect(&mut pm, x, y, rw, rh, c.menu_hover);
                }
                draw_glyph(&mut pm, *glyph, [x, y, rw, rh], scale, c.menu_text);
            }
            MenuItem::Search { text: typed } => {
                fill_rect(&mut pm, x, y, rw, rh, Color::hex(0x2B2B2B));
                let (label, color) = if typed.is_empty() {
                    ("Type to search", Color::hex(0x999999))
                } else {
                    (*typed, c.menu_text)
                };
                let st = style(theme.font_size, color);
                let line_h = (st.size * 1.33).ceil() as i32;
                text.draw(
                    &mut pm,
                    label,
                    x + px(12),
                    y + (rh - line_h) / 2,
                    Some((rw - px(24)) as f32),
                    &st,
                );
            }
            MenuItem::Header { letter } => {
                let st = style(theme.font_size, c.menu_text);
                let line_h = (st.size * 1.33).ceil() as i32;
                text.draw(
                    &mut pm,
                    &letter.to_string(),
                    x + px(12),
                    y + (rh - line_h) / 2,
                    None,
                    &st,
                );
            }
            MenuItem::AppRow {
                icon,
                name,
                highlight,
            } => {
                if *highlight {
                    fill_rect(&mut pm, x, y, rw, rh, c.menu_hover);
                }
                let icon_px = px(ROW_ICON);
                draw_icon(
                    &mut pm,
                    text,
                    *icon,
                    name,
                    [x + px(12), y + (rh - icon_px) / 2, icon_px],
                    theme,
                );
                let st = style(theme.font_size, c.menu_text);
                let line_h = (st.size * 1.33).ceil() as i32;
                let text_x = x + px(12) + icon_px + px(12);
                text.draw(
                    &mut pm,
                    name,
                    text_x,
                    y + (rh - line_h) / 2,
                    Some((x + rw - text_x - px(8)) as f32),
                    &st,
                );
            }
            MenuItem::Tile { icon, name, hover } => {
                fill_rect(&mut pm, x, y, rw, rh, c.accent);
                if *hover {
                    stroke_rect(&mut pm, x, y, rw, rh, px(2).max(1), Color::hex(0xFFFFFF));
                }
                let icon_px = px(TILE_ICON);
                draw_icon(
                    &mut pm,
                    text,
                    *icon,
                    name,
                    [x + (rw - icon_px) / 2, y + px(14), icon_px],
                    theme,
                );
                let st = style(11.0, Color::hex(0xFFFFFF));
                let line_h = (st.size * 1.33).ceil() as i32;
                text.draw(
                    &mut pm,
                    name,
                    x + px(6),
                    y + rh - line_h - px(4),
                    Some((rw - px(12)) as f32),
                    &st,
                );
            }
            MenuItem::PowerBox => {
                fill_rect(&mut pm, x, y, rw, rh, Color::hex(0x2B2B2B));
                stroke_rect(&mut pm, x, y, rw, rh, px(1).max(1), Color::hex(0x474747));
            }
            MenuItem::PowerRow { label, hover } => {
                if *hover {
                    fill_rect(&mut pm, x, y, rw, rh, c.menu_hover);
                }
                let st = style(theme.font_size, c.menu_text);
                let line_h = (st.size * 1.33).ceil() as i32;
                text.draw(&mut pm, label, x + px(16), y + (rh - line_h) / 2, None, &st);
            }
        }
    }
    pm
}

/// Ícone do app; sem ícone, um quadrado na cor de destaque com a primeira letra.
fn draw_icon(
    pm: &mut Pixmap,
    text: &mut Text,
    icon: Option<&Pixmap>,
    name: &str,
    at: [i32; 3],
    theme: &Theme,
) {
    let [x, y, size] = at;
    if let Some(image) = icon {
        pm.draw_pixmap(
            x,
            y,
            image.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        return;
    }
    fill_rect(pm, x, y, size, size, theme.colors.accent);
    let letter: String = name.chars().next().unwrap_or('?').to_uppercase().collect();
    let st = Style {
        family: &theme.font,
        size: size as f32 * 0.55,
        color: Color::hex(0xFFFFFF),
    };
    let (lw, lh) = text.measure(&letter, &st);
    text.draw(
        pm,
        &letter,
        x + ((size as f32 - lw) / 2.0) as i32,
        y + ((size as f32 - lh) / 2.0) as i32,
        None,
        &st,
    );
}

/// Os ícones da coluna: traços brancos de ~16 pontos, centrados no botão.
fn draw_glyph(pm: &mut Pixmap, glyph: Glyph, area: [i32; 4], scale: f64, color: Color) {
    let [x, y, w, h] = area;
    let s = scale as f32;
    let (cx, cy) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
    let mut pb = PathBuilder::new();
    match glyph {
        Glyph::User => {
            pb.push_circle(cx, cy - 3.0 * s, 3.5 * s);
            pb.move_to(cx - 7.0 * s, cy + 8.0 * s);
            pb.quad_to(cx - 7.0 * s, cy + 1.5 * s, cx, cy + 1.5 * s);
            pb.quad_to(cx + 7.0 * s, cy + 1.5 * s, cx + 7.0 * s, cy + 8.0 * s);
        }
        Glyph::Folder => {
            pb.move_to(cx - 8.0 * s, cy - 6.0 * s);
            pb.line_to(cx - 3.0 * s, cy - 6.0 * s);
            pb.line_to(cx - 1.0 * s, cy - 4.0 * s);
            pb.line_to(cx + 8.0 * s, cy - 4.0 * s);
            pb.line_to(cx + 8.0 * s, cy + 6.0 * s);
            pb.line_to(cx - 8.0 * s, cy + 6.0 * s);
            pb.close();
        }
        Glyph::Picture => {
            pb.move_to(cx - 8.0 * s, cy - 6.0 * s);
            pb.line_to(cx + 8.0 * s, cy - 6.0 * s);
            pb.line_to(cx + 8.0 * s, cy + 6.0 * s);
            pb.line_to(cx - 8.0 * s, cy + 6.0 * s);
            pb.close();
            pb.move_to(cx - 6.0 * s, cy + 4.0 * s);
            pb.line_to(cx - 1.0 * s, cy - 1.0 * s);
            pb.line_to(cx + 2.0 * s, cy + 2.0 * s);
            pb.line_to(cx + 4.0 * s, cy);
            pb.line_to(cx + 6.0 * s, cy + 4.0 * s);
        }
        Glyph::Gear => {
            pb.push_circle(cx, cy, 3.0 * s);
            pb.push_circle(cx, cy, 6.0 * s);
            // Oito dentes.
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                let (sin, cos) = angle.sin_cos();
                pb.move_to(cx + cos * 6.0 * s, cy + sin * 6.0 * s);
                pb.line_to(cx + cos * 8.5 * s, cy + sin * 8.5 * s);
            }
        }
        Glyph::Power => {
            // Arco aberto em cima e o traço vertical.
            let r = 7.0 * s;
            let start = -std::f32::consts::FRAC_PI_2 + 0.6;
            let steps = 24;
            for i in 0..=steps {
                let angle = start + (std::f32::consts::TAU - 1.2) * i as f32 / steps as f32;
                let (sin, cos) = angle.sin_cos();
                let (px, py) = (cx + cos * r, cy + 1.0 * s + sin * r);
                if i == 0 {
                    pb.move_to(px, py)
                } else {
                    pb.line_to(px, py)
                }
            }
            pb.move_to(cx, cy - 8.0 * s);
            pb.line_to(cx, cy);
        }
    }
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(sk(color));
    let stroke = Stroke {
        width: (1.5 * s).max(1.0),
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn menu_pixels() {
        let theme = Theme::default();
        let mut text = Text::new();
        let items = [
            Placed {
                rect: [0, 560, 48, 48],
                item: MenuItem::StripButton {
                    glyph: Glyph::Gear,
                    hover: true,
                },
            },
            Placed {
                rect: [0, 592, 48, 48],
                item: MenuItem::StripButton {
                    glyph: Glyph::Power,
                    hover: false,
                },
            },
            Placed {
                rect: [48, 0, 320, 40],
                item: MenuItem::Search { text: "" },
            },
            Placed {
                rect: [48, 40, 320, 36],
                item: MenuItem::Header { letter: 'A' },
            },
            Placed {
                rect: [48, 76, 320, 36],
                item: MenuItem::AppRow {
                    icon: None,
                    name: "Atom",
                    highlight: true,
                },
            },
            Placed {
                rect: [376, 8, 96, 96],
                item: MenuItem::Tile {
                    icon: None,
                    name: "Konsole",
                    hover: false,
                },
            },
        ];
        let pm = render_start_menu(&mut text, &theme, (680, 640), 1.0, &items);
        assert_eq!((pm.width(), pm.height()), (680, 640));
        assert_eq!(pixel(&pm, 600, 400), Some(Color::hex(0x1F1F1F)));
        assert_eq!(pixel(&pm, 2, 562), Some(Color::hex(0x3D3D3D)));
        assert_eq!(pixel(&pm, 300, 2), Some(Color::hex(0x2B2B2B)));
        assert_eq!(pixel(&pm, 300, 80), Some(Color::hex(0x3D3D3D)));
        assert_eq!(pixel(&pm, 378, 10), Some(Color::hex(0x0078D7)));
        // A engrenagem tem traços brancos no meio do botão.
        let white = (0..48)
            .flat_map(|x| (560..608).map(move |y| (x, y)))
            .filter(|&(x, y)| pm.pixel(x, y).is_some_and(|p| p.red() > 200));
        assert!(white.count() > 20);
    }
}
