//! A tela de bloqueio (Windows 10, sem efeitos): relógio grande embaixo à esquerda,
//! e no meio a conta, o nome e a senha (em bolinhas). O fundo (papel de parede ou a
//! cor da área de trabalho) o compositor desenha atrás.

use clover_config::Theme;

use crate::draw_list::DrawList;
use crate::text::{Style, Text};
use crate::{Color, fill_circle};

/// O que a tela mostra.
pub struct LockView<'a> {
    pub time: &'a str,
    pub date: &'a str,
    pub name: &'a str,
    /// Quantas letras a senha tem (cada uma vira uma bolinha).
    pub password_len: usize,
    pub message: Option<&'a str>,
    /// Conferindo a senha (o campo fica apagado).
    pub checking: bool,
}

/// Desenha numa tela de `size` pontos lógicos, na escala `scale`.
pub fn render_lock(
    text: &mut Text,
    theme: &Theme,
    size: (i32, i32),
    scale: f64,
    view: &LockView,
) -> DrawList {
    let px = |v: f32| (v as f64 * scale).round() as i32;
    let (w, h) = (size.0 as f32, size.1 as f32);
    let mut list = DrawList::new(px(w).max(1) as u32, px(h).max(1) as u32);
    let white = Color::hex(0xFFFFFF);
    let style = |size: f32| Style {
        family: &theme.font,
        size: size * scale as f32,
        color: white,
    };

    // Relógio embaixo à esquerda.
    let big = style(96.0);
    let (_, time_h) = text.measure(view.time, &big);
    let date_style = style(32.0);
    let (_, date_h) = text.measure(view.date, &date_style);
    let bottom = px(h - 64.0);
    list.text(
        px(48.0),
        bottom - date_h as i32 - time_h as i32,
        view.time,
        &big,
        None,
    );
    list.text(px(52.0), bottom - date_h as i32, view.date, &date_style, None);

    // A conta no meio.
    let cx = w / 2.0;
    let top = h * 0.25;
    circle(&mut list, px(cx), px(top + 80.0), px(80.0), Color::hex(0x5A5A5A));
    let initial: String = view.name.chars().next().unwrap_or('?').to_uppercase().collect();
    let letter = style(64.0);
    let (lw, lh) = text.measure(&initial, &letter);
    list.text(
        px(cx) - (lw / 2.0) as i32,
        px(top + 80.0) - (lh / 2.0) as i32,
        &initial,
        &letter,
        None,
    );
    let name_style = style(28.0);
    let (nw, _) = text.measure(view.name, &name_style);
    list.text(
        px(cx) - (nw / 2.0) as i32,
        px(top + 176.0),
        view.name,
        &name_style,
        None,
    );

    // Campo da senha: caixa preta com borda branca; bolinhas no lugar das letras.
    let (bx, by, bw, bh) = (cx - 150.0, top + 230.0, 300.0, 36.0);
    let border = if view.checking {
        Color::hex(0x777777)
    } else {
        white
    };
    list.rect(px(bx), px(by), px(bw), px(bh), Color::hex(0x000000));
    list.stroke(px(bx), px(by), px(bw), px(bh), px(2.0).max(1), border);
    if view.password_len == 0 {
        let hint = Style {
            color: Color::hex(0x999999),
            ..style(14.0)
        };
        let (_, hh) = text.measure("Password", &hint);
        list.text(
            px(bx + 10.0),
            px(by + bh / 2.0) - (hh / 2.0) as i32,
            "Password",
            &hint,
            None,
        );
    }
    for i in 0..view.password_len.min(24) {
        let dot_x = bx + 16.0 + i as f32 * 11.0;
        circle(&mut list, px(dot_x), px(by + bh / 2.0), px(3.5).max(1), white);
    }
    if let Some(message) = view.message {
        let m = style(14.0);
        let (mw, _) = text.measure(message, &m);
        list.text(px(cx) - (mw / 2.0) as i32, px(by + bh + 14.0), message, &m, None);
    }
    list
}

/// Um círculo cheio de raio `r` com o centro em (cx, cy), numa imagem pequena.
fn circle(list: &mut DrawList, cx: i32, cy: i32, r: i32, color: Color) {
    let size = 2 * r + 2;
    list.shape(cx - r - 1, cy - r - 1, size, size, |pm| {
        fill_circle(pm, (r + 1) as f32, (r + 1) as f32, r as f32, color)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn lock_pixels() {
        let theme = Theme::default();
        let mut text = Text::new();
        let view = LockView {
            time: "10:42",
            date: "Monday, November 16",
            name: "maria",
            password_len: 3,
            message: None,
            checking: false,
        };
        let pm = render_lock(&mut text, &theme, (1280, 800), 1.0, &view).to_pixmap(&mut text);
        // O resto é transparente (o papel de parede aparece atrás).
        assert_eq!(pixel(&pm, 1200, 50).unwrap().a, 0);
        // Círculo da conta e o campo da senha (com as bolinhas).
        assert_eq!(pixel(&pm, 640, 210), Some(Color::hex(0x5A5A5A)));
        assert_eq!(pixel(&pm, 506, 448), Some(Color::hex(0xFFFFFF)));
        assert_eq!(pixel(&pm, 760, 448), Some(Color::hex(0x000000)));
    }
}
