//! O cartão de uma notificação, no visual do Windows 10: o aviso no canto da tela
//! (com o ícone e o nome do app em cima e borda) e o mesmo cartão dentro da Central
//! de Ações (sem o cabeçalho, que lá é o nome do grupo, e com a hora).
//!
//! As posições (`card_layout`, `card_hit`) são puras: o compositor usa as mesmas
//! para saber se o clique foi no ×, num botão de ação ou no corpo.

use clover_config::Theme;

use crate::Color;
use crate::Pixmap;
use crate::draw_list::DrawList;
use crate::icons::{Caption, draw_caption};
use crate::text::{Style, Text, bold};

/// Largura do aviso no canto da tela.
pub const TOAST_W: i32 = 364;
/// Margem por dentro do cartão.
const PAD: i32 = 12;
/// Altura do cabeçalho (ícone e nome do app), só no aviso.
const HEADER_H: i32 = 28;
const TITLE_H: i32 = 22;
const BODY_H: i32 = 20;
const BUTTON_H: i32 = 32;
/// Lado do ícone do app no cabeçalho.
pub const ICON: i32 = 16;

const BORDER: Color = Color::hex(0x474747);

/// Um retângulo `[x, y, largura, altura]` a partir do canto do cartão.
pub type Rect = [i32; 4];

/// O que um cartão mostra.
#[derive(Clone)]
pub struct Card<'a> {
    pub app_name: &'a str,
    pub icon: Option<&'a Pixmap>,
    pub summary: &'a str,
    pub body: &'a str,
    /// A hora (só na Central).
    pub time: Option<&'a str>,
    /// Os rótulos dos botões de ação (sem a ação `default`, que é o corpo).
    pub buttons: Vec<&'a str>,
    pub hover: Option<CardHit>,
    /// O aviso no canto da tela (com cabeçalho e borda); senão, o cartão da Central.
    pub toast: bool,
}

/// Onde o clique caiu num cartão.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardHit {
    Body,
    Close,
    Action(usize),
}

/// As partes de um cartão.
#[derive(Debug, PartialEq)]
pub struct CardLayout {
    pub height: i32,
    pub close: Rect,
    pub buttons: Vec<Rect>,
    /// Onde começa o título.
    pub title_y: i32,
}

/// Calcula as partes de um cartão de `width` de largura. `header`: com o ícone e o
/// nome do app em cima (o aviso).
pub fn card_layout(width: i32, header: bool, has_body: bool, buttons: usize) -> CardLayout {
    let mut y = PAD;
    if header {
        y += HEADER_H;
    }
    let title_y = y;
    y += TITLE_H;
    if has_body {
        y += BODY_H;
    }
    let mut rects = Vec::new();
    if buttons > 0 {
        y += 8;
        let n = buttons as i32;
        let gap = 4;
        let button_w = (width - 2 * PAD - (n - 1) * gap) / n;
        for i in 0..n {
            rects.push([PAD + i * (button_w + gap), y, button_w, BUTTON_H]);
        }
        y += BUTTON_H;
    }
    CardLayout {
        height: y + PAD,
        close: [width - 36, 6, 28, 28],
        buttons: rects,
        title_y,
    }
}

fn inside(rect: Rect, x: i32, y: i32) -> bool {
    let [rx, ry, rw, rh] = rect;
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

/// A parte do cartão em `(x, y)` (a partir do canto dele).
pub fn card_hit(layout: &CardLayout, width: i32, x: i32, y: i32) -> Option<CardHit> {
    if inside(layout.close, x, y) {
        return Some(CardHit::Close);
    }
    for (i, rect) in layout.buttons.iter().enumerate() {
        if inside(*rect, x, y) {
            return Some(CardHit::Action(i));
        }
    }
    inside([0, 0, width, layout.height], x, y).then_some(CardHit::Body)
}

/// Desenha um cartão em `list`, com o canto em `(x, y)` (pixels): o aviso (com
/// cabeçalho e borda, `card.toast`) ou o cartão da Central.
pub fn render_card(
    list: &mut DrawList,
    text: &mut Text,
    theme: &Theme,
    scale: f64,
    at: (i32, i32),
    width: i32,
    card: &Card,
) {
    let toast = card.toast;
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let (x0, y0) = at;
    let c = &theme.colors;
    let shape = card_layout(width, toast, !card.body.is_empty(), card.buttons.len());
    let (w, h) = (px(width), px(shape.height));
    let background = if card.hover == Some(CardHit::Body) && !toast {
        c.menu_hover
    } else {
        c.menu
    };
    list.rect(x0, y0, w, h, background);
    // Uma linha de texto em (x, y) pontos a partir do canto do cartão.
    let draw = |list: &mut DrawList, x: i32, y: i32, line: &str, look: (f32, Color, &str), max: i32| {
        let (size, color, family) = look;
        let style = Style {
            family,
            size: size * scale as f32,
            color,
        };
        list.text(x0 + px(x), y0 + px(y), line, &style, Some(px(max) as f32));
    };
    let font = theme.font.as_str();
    if toast {
        // O ícone já vem do tamanho certo (`ICON` × escala).
        if let Some(icon) = card.icon {
            list.image(x0 + px(PAD), y0 + px(PAD), std::sync::Arc::new(icon.clone()));
        }
        // Sem ícone, o nome do app começa na margem.
        let name_x = if card.icon.is_some() { PAD + ICON + 8 } else { PAD };
        draw(
            list,
            name_x,
            PAD,
            card.app_name,
            (12.0, c.text_dim, font),
            width - 90,
        );
    }
    let title_family = bold(font);
    let time_w = if card.time.is_some() { 56 } else { 0 };
    draw(
        list,
        PAD,
        shape.title_y,
        card.summary,
        (14.0, c.menu_text, title_family.as_str()),
        width - 2 * PAD - 36 - time_w,
    );
    if let Some(time) = card.time {
        draw(
            list,
            width - 36 - time_w,
            shape.title_y + 2,
            time,
            (12.0, c.text_dim, font),
            time_w,
        );
    }
    if !card.body.is_empty() {
        draw(
            list,
            PAD,
            shape.title_y + TITLE_H,
            card.body,
            (13.0, c.menu_text, font),
            width - 2 * PAD,
        );
    }
    for (i, (rect, label)) in shape.buttons.iter().zip(&card.buttons).enumerate() {
        let [bx, by, bw, bh] = rect.map(px);
        let hover = card.hover == Some(CardHit::Action(i));
        list.rect(
            x0 + bx,
            y0 + by,
            bw,
            bh,
            if hover { c.control_hover } else { c.control },
        );
        let label_style = Style {
            family: font,
            size: 13.0 * scale as f32,
            color: c.menu_text,
        };
        let (tw, th) = text.measure(label, &label_style);
        list.text(
            x0 + bx + (bw - tw as i32) / 2,
            y0 + by + (bh - th as i32) / 2,
            label,
            &label_style,
            Some(bw as f32),
        );
    }
    // O × de fechar (fundo mais claro com o mouse em cima).
    let [cx, cy, cw, ch] = shape.close.map(px);
    if card.hover == Some(CardHit::Close) {
        list.rect(x0 + cx, y0 + cy, cw, ch, c.control_hover);
    }
    let cross = c.menu_text;
    list.shape(x0 + cx, y0 + cy, cw, ch, |pm| {
        draw_caption(pm, Caption::Close, [0, 0, cw, ch], scale, cross)
    });
    if toast {
        list.stroke(x0, y0, w, h, px(1).max(1), BORDER);
    }
}

/// Desenha um aviso sozinho (o compositor guarda uma imagem por aviso).
pub fn render_toast(text: &mut Text, theme: &Theme, scale: f64, card: &Card) -> DrawList {
    let shape = card_layout(TOAST_W, true, !card.body.is_empty(), card.buttons.len());
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let mut list = DrawList::new(px(TOAST_W) as u32, px(shape.height) as u32);
    render_card(&mut list, text, theme, scale, (0, 0), TOAST_W, card);
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn card_parts() {
        let plain = card_layout(TOAST_W, true, true, 0);
        assert_eq!(plain.height, PAD + HEADER_H + TITLE_H + BODY_H + PAD);
        let with_buttons = card_layout(TOAST_W, true, true, 2);
        assert_eq!(with_buttons.buttons.len(), 2);
        let [x0, y, w, _] = with_buttons.buttons[0];
        let [x1, ..] = with_buttons.buttons[1];
        assert_eq!(x1, x0 + w + 4);
        assert_eq!(
            card_hit(&with_buttons, TOAST_W, x1 + 2, y + 2),
            Some(CardHit::Action(1))
        );
        let [cx, cy, ..] = with_buttons.close;
        assert_eq!(
            card_hit(&with_buttons, TOAST_W, cx + 2, cy + 2),
            Some(CardHit::Close)
        );
        assert_eq!(card_hit(&with_buttons, TOAST_W, 20, 30), Some(CardHit::Body));
        // Na Central, sem cabeçalho: o título sobe.
        assert_eq!(card_layout(300, false, false, 0).title_y, PAD);
    }

    #[test]
    fn toast_has_a_border_and_the_title() {
        let theme = Theme::default();
        let mut text = Text::new();
        let card = Card {
            app_name: "Builder",
            icon: None,
            summary: "Build finished",
            body: "All tests passed",
            time: None,
            buttons: vec!["Reply"],
            hover: None,
            toast: true,
        };
        let pm = render_toast(&mut text, &theme, 1.0, &card).to_pixmap(&mut text);
        assert_eq!(crate::pixel(&pm, 0, 5), Some(BORDER));
        assert_eq!(crate::pixel(&pm, 5, 5), Some(theme.colors.menu));
        // Texto claro na linha do título.
        let y = (PAD + HEADER_H + 8) as u32;
        let bright = (PAD as u32..200)
            .filter(|x| crate::pixel(&pm, *x, y).is_some_and(|c| c.r > 150))
            .count();
        assert!(bright > 3, "{bright}");
    }
}
