//! Desenho do painel da bateria do Windows 10 (o clique no ícone da bateria): o
//! ícone grande, a porcentagem em letras grandes, a frase de estado ("2 h 30 min
//! remaining", "Charging"...) e o link "Battery settings".

use clover_config::Theme;

use crate::Color;
use crate::draw_list::DrawList;
use crate::indicators::{Indicator, draw_indicator};
use crate::text::Style;

pub const WIDTH: i32 = 360;
pub const HEIGHT: i32 = 128;
/// O link "Battery settings" `[x, y, largura, altura]`.
pub const SETTINGS: [i32; 4] = [8, 90, 140, 26];

const BORDER: Color = Color::hex(0x474747);

/// `status`: a frase de estado; `None` quando não dá para dizer nada além da
/// porcentagem.
pub fn render(
    theme: &Theme,
    scale: f64,
    percent: u8,
    plugged: bool,
    status: Option<&str>,
    settings_hover: bool,
) -> DrawList {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let c = &theme.colors;
    let mut list = DrawList::new(px(WIDTH) as u32, px(HEIGHT) as u32);
    list.rect(0, 0, px(WIDTH), px(HEIGHT), c.menu);
    // O ícone com o dobro do tamanho do painel.
    let s = 2.5 * scale as f32;
    let battery = Indicator::Battery { percent, plugged };
    list.shape(px(12), px(12), px(56), px(56), |pm| {
        draw_indicator(pm, battery, 26.0 * s / 2.5, 28.0 * s / 2.5, s)
    });
    let big = Style {
        family: &theme.font,
        size: 36.0 * scale as f32,
        color: c.menu_text,
    };
    list.text(px(80), px(12), &format!("{percent}%"), &big, None);
    if let Some(status) = status {
        let small = Style {
            family: &theme.font,
            size: 13.0 * scale as f32,
            color: c.text_dim,
        };
        list.text(px(80), px(58), status, &small, Some(px(WIDTH - 92) as f32));
    }
    let [sx, sy, sw, sh] = SETTINGS.map(px);
    if settings_hover {
        list.rect(sx, sy, sw, sh, c.menu_hover);
    }
    let link = Style {
        family: &theme.font,
        size: 14.0 * scale as f32,
        color: c.accent,
    };
    list.text(sx + px(4), sy + px(4), "Battery settings", &link, None);
    list.stroke(0, 0, px(WIDTH), px(HEIGHT), px(1).max(1), BORDER);
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Text;

    #[test]
    fn draws_the_link_hover_and_the_level() {
        let theme = Theme::default();
        let mut text = Text::new();
        let list = render(&theme, 1.0, 76, false, Some("2 h 30 min remaining"), true);
        let pm = list.to_pixmap(&mut text);
        // O fundo do link com o mouse em cima, no canto de baixo à direita dele.
        let [sx, sy, sw, sh] = SETTINGS;
        assert_eq!(
            crate::pixel(&pm, (sx + sw - 2) as u32, (sy + sh - 2) as u32),
            Some(theme.colors.menu_hover)
        );
        // O ícone tem branco (o nível cheio da bateria).
        let white = (12..68)
            .flat_map(|y| (12..68).map(move |x| (x, y)))
            .filter(|(x, y)| crate::pixel(&pm, *x, *y).is_some_and(|c| c == Color::hex(0xFFFFFF)))
            .count();
        assert!(white > 50, "{white}");
    }
}
