//! Barra de título das janelas no modo float (Windows 10, efeitos desligados):
//! fundo preto, título à esquerda, botões minimizar/maximizar/fechar de 46 px à
//! direita; o fechar fica vermelho com o mouse em cima.

use clover_config::Theme;

use crate::Color;
use crate::draw_list::DrawList;
use crate::icons::{Caption, draw_caption};
use crate::text::{Style, Text};

/// Botão da barra de título.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Button {
    Minimize,
    Maximize,
    Close,
}

/// Estado da barra a desenhar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TitleState<'a> {
    pub title: &'a str,
    pub active: bool,
    pub maximized: bool,
    pub hover: Option<Button>,
    pub pressed: Option<Button>,
}

/// Posição (x, largura) de cada botão em pontos lógicos, da esquerda para a direita.
pub fn buttons(width: i32, theme: &Theme) -> [(Button, i32, i32); 3] {
    let bw = theme.button_width;
    [
        (Button::Minimize, width - 3 * bw, bw),
        (Button::Maximize, width - 2 * bw, bw),
        (Button::Close, width - bw, bw),
    ]
}

/// Qual botão está em `(x, y)` (pontos lógicos relativos à barra).
pub fn hit(width: i32, x: f64, y: f64, theme: &Theme) -> Option<Button> {
    if y < 0.0 || y >= theme.title_height as f64 {
        return None;
    }
    buttons(width, theme)
        .into_iter()
        .find(|(_, bx, bw)| x >= *bx as f64 && x < (*bx + *bw) as f64)
        .map(|(b, _, _)| b)
}

/// Desenha a barra com `width` pontos lógicos de largura, na escala `scale`.
pub fn render_titlebar(text: &mut Text, theme: &Theme, width: i32, scale: f64, st: &TitleState) -> DrawList {
    let c = &theme.colors;
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let (w, h) = (px(width).max(1), px(theme.title_height).max(1));
    let mut list = DrawList::new(w as u32, h as u32);
    let bg = if st.active {
        c.titlebar_active
    } else {
        c.titlebar_inactive
    };
    let fg = if st.active {
        c.title_text_active
    } else {
        c.title_text_inactive
    };
    list.rect(0, 0, w, h, bg);

    let mut buttons_x = w;
    for (b, bx, bw) in buttons(width, theme) {
        let (x0, x1) = (px(bx), px(bx + bw));
        buttons_x = buttons_x.min(x0);
        let (bg_btn, fg_btn) = button_colors(theme, b, st, fg);
        if let Some(bg_btn) = bg_btn {
            list.rect(x0, 0, x1 - x0, h, bg_btn);
        }
        let icon = match b {
            Button::Minimize => Caption::Minimize,
            Button::Maximize if st.maximized => Caption::Restore,
            Button::Maximize => Caption::Maximize,
            Button::Close => Caption::Close,
        };
        list.shape(x0, 0, x1 - x0, h, |pm| {
            draw_caption(pm, icon, [0, 0, x1 - x0, h], scale, fg_btn)
        });
    }

    let style = Style {
        family: &theme.font,
        size: (theme.font_size as f64 * scale) as f32,
        color: fg,
    };
    let pad = px(12);
    let line_h = (style.size * 1.33).ceil() as i32;
    let max_w = (buttons_x - pad * 2).max(0) as f32;
    if max_w > 0.0 {
        list.text(pad, (h - line_h) / 2, st.title, &style, Some(max_w));
    }
    let _ = text;
    list
}

/// Barra de título (ou aba) de uma janela no modo tiling: como no i3, sem botões;
/// cores do Windows 10 (preta com foco, cinza sem). `width`/`height` em pontos lógicos.
/// Uma linha de 1 px à direita separa as abas vizinhas.
pub fn render_tile_title(
    text: &mut Text,
    theme: &Theme,
    width: i32,
    height: i32,
    scale: f64,
    title: &str,
    focused: bool,
) -> DrawList {
    let c = &theme.colors;
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let (w, h) = (px(width).max(1), px(height).max(1));
    let mut list = DrawList::new(w as u32, h as u32);
    let (bg, fg) = if focused {
        (c.titlebar_active, c.title_text_active)
    } else {
        (c.titlebar_inactive, c.title_text_inactive)
    };
    list.rect(0, 0, w, h, bg);
    list.rect(w - 1, 0, 1, h, c.border_inactive);

    let style = Style {
        family: &theme.font,
        size: (theme.font_size as f64 * scale) as f32,
        color: fg,
    };
    let pad = px(8);
    let line_h = (style.size * 1.33).ceil() as i32;
    let max_w = (w - pad * 2).max(0) as f32;
    if max_w > 0.0 {
        list.text(pad, (h - line_h) / 2, title, &style, Some(max_w));
    }
    let _ = text;
    list
}

/// Fundo (se houver) e cor do ícone de um botão.
fn button_colors(theme: &Theme, b: Button, st: &TitleState, fg: Color) -> (Option<Color>, Color) {
    let c = &theme.colors;
    let white = Color::hex(0xFFFFFF);
    let pressed = st.pressed == Some(b);
    let hover = st.hover == Some(b);
    match (b, pressed, hover) {
        (Button::Close, true, _) => (Some(c.close_pressed), white),
        (Button::Close, false, true) => (Some(c.close_hover), white),
        (_, true, _) => (Some(c.button_pressed), fg),
        (_, false, true) => (Some(c.button_hover), fg),
        _ => (None, fg),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    fn st(hover: Option<Button>) -> TitleState<'static> {
        TitleState {
            title: "Test",
            active: true,
            maximized: false,
            hover,
            pressed: None,
        }
    }

    #[test]
    fn hit_testing() {
        let t = Theme::default();
        assert_eq!(hit(400, 399.0, 10.0, &t), Some(Button::Close));
        assert_eq!(hit(400, 354.0, 10.0, &t), Some(Button::Close));
        assert_eq!(hit(400, 353.0, 10.0, &t), Some(Button::Maximize));
        assert_eq!(hit(400, 308.0, 10.0, &t), Some(Button::Maximize));
        assert_eq!(hit(400, 262.0, 10.0, &t), Some(Button::Minimize));
        assert_eq!(hit(400, 261.0, 10.0, &t), None);
        assert_eq!(hit(400, 399.0, 30.0, &t), None);
    }

    #[test]
    fn colors() {
        let t = Theme::default();
        let mut text = Text::new();
        // Normal: barra preta (canto do botão fechar também preto).
        let pm = render_titlebar(&mut text, &t, 400, 1.0, &st(None)).to_pixmap(&mut text);
        assert_eq!((pm.width(), pm.height()), (400, 30));
        assert_eq!(pixel(&pm, 398, 1), Some(Color::hex(0x000000)));
        // Mouse no fechar: fundo vermelho do Windows 10.
        let pm = render_titlebar(&mut text, &t, 400, 1.0, &st(Some(Button::Close))).to_pixmap(&mut text);
        assert_eq!(pixel(&pm, 398, 1), Some(Color::hex(0xE81123)));
        assert_eq!(pixel(&pm, 352, 1), Some(Color::hex(0x000000)));
        // Mouse no maximizar: cinza bem escuro, fechar continua preto.
        let pm = render_titlebar(&mut text, &t, 400, 1.0, &st(Some(Button::Maximize))).to_pixmap(&mut text);
        assert_eq!(pixel(&pm, 352, 1), Some(Color::hex(0x1A1A1A)));
        assert_eq!(pixel(&pm, 398, 1), Some(Color::hex(0x000000)));
        // Inativa: cinza.
        let mut s = st(None);
        s.active = false;
        let pm = render_titlebar(&mut text, &t, 400, 1.0, &s).to_pixmap(&mut text);
        assert_eq!(pixel(&pm, 200, 1), Some(Color::hex(0x2B2B2B)));
    }

    #[test]
    fn tile_title() {
        let t = Theme::default();
        let mut text = Text::new();
        let pm = render_tile_title(&mut text, &t, 300, 24, 1.0, "Tab", true).to_pixmap(&mut text);
        assert_eq!((pm.width(), pm.height()), (300, 24));
        assert_eq!(pixel(&pm, 200, 2), Some(Color::hex(0x000000)));
        assert_eq!(pixel(&pm, 299, 2), Some(Color::hex(0x2B2B2B)));
        let pm = render_tile_title(&mut text, &t, 300, 24, 1.0, "Tab", false).to_pixmap(&mut text);
        assert_eq!(pixel(&pm, 200, 2), Some(Color::hex(0x2B2B2B)));
    }

    #[test]
    fn hidpi() {
        let t = Theme::default();
        let mut text = Text::new();
        let pm = render_titlebar(&mut text, &t, 400, 2.0, &st(Some(Button::Close))).to_pixmap(&mut text);
        assert_eq!((pm.width(), pm.height()), (800, 60));
        assert_eq!(pixel(&pm, 797, 2), Some(Color::hex(0xE81123)));
        assert_eq!(pixel(&pm, 700, 2), Some(Color::hex(0x000000)));
    }
}

#[cfg(test)]
mod fractional {
    use super::*;

    #[test]
    fn buttons_visible_at_125() {
        let t = Theme::default();
        let mut text = Text::new();
        let st = TitleState {
            title: "x",
            active: true,
            maximized: false,
            hover: None,
            pressed: None,
        };
        let pm = render_titlebar(&mut text, &t, 1126, 1.25, &st).to_pixmap(&mut text);
        let w = pm.width();
        let bright = (w - 200..w)
            .flat_map(|x| (0..pm.height()).map(move |y| (x, y)))
            .filter(|&(x, y)| pm.pixel(x, y).unwrap().red() > 100)
            .count();
        assert!(bright > 20, "{bright} {}x{}", w, pm.height());
    }
}
