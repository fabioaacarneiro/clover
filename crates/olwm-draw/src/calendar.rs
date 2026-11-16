//! O calendário que abre ao clicar no relógio do painel (Windows 10, sem
//! transparência): hora grande, data por extenso, mês com setas e a grade dos dias.

use olwm_config::Theme;
use tiny_skia::{Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::text::{Style, Text};
use crate::{Color, fill_rect, sk, stroke_rect};

/// Medidas (pontos lógicos).
pub const CELL: i32 = 48;
pub const PAD: i32 = 12;
pub const WIDTH: i32 = 7 * CELL + 2 * PAD;
/// Onde começa cada parte, de cima para baixo.
const TIME_Y: i32 = 12;
const DATE_Y: i32 = 62;
const SEPARATOR_Y: i32 = 96;
const MONTH_Y: i32 = 108;
const WEEKDAYS_Y: i32 = 152;
const GRID_Y: i32 = 184;
pub const HEIGHT: i32 = GRID_Y + 6 * CELL + PAD;
/// Setas de mês anterior/seguinte (40×40, à direita do nome do mês).
const ARROW: i32 = 40;

/// Retângulo `[x, y, w, h]` da casa `i` da grade (0..42).
pub fn cell_rect(i: usize) -> [i32; 4] {
    let (col, row) = ((i % 7) as i32, (i / 7) as i32);
    [PAD + col * CELL, GRID_Y + row * CELL, CELL, CELL]
}

/// Retângulo da seta: `forward = false` → mês anterior (▲), `true` → seguinte (▼).
pub fn arrow_rect(forward: bool) -> [i32; 4] {
    let x = WIDTH - PAD - if forward { ARROW } else { 2 * ARROW };
    [x, MONTH_Y, ARROW, ARROW]
}

/// Um dia da grade, pronto para desenhar.
pub struct DayView {
    pub label: String,
    pub in_month: bool,
    pub today: bool,
    pub hover: bool,
}

/// Tudo o que o calendário mostra.
pub struct CalendarView<'a> {
    pub time: &'a str,
    pub date: &'a str,
    pub month_title: &'a str,
    pub weekdays: &'a [&'a str],
    pub days: &'a [DayView],
    /// Mouse em cima de uma seta: `Some(false)` = anterior, `Some(true)` = seguinte.
    pub arrow_hover: Option<bool>,
}

pub fn render_calendar(text: &mut Text, theme: &Theme, scale: f64, view: &CalendarView) -> Pixmap {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let mut pm = Pixmap::new(px(WIDTH) as u32, px(HEIGHT) as u32).expect("calendário com tamanho válido");
    let c = &theme.colors;
    fill_rect(&mut pm, 0, 0, px(WIDTH), px(HEIGHT), c.menu);
    stroke_rect(
        &mut pm,
        0,
        0,
        px(WIDTH),
        px(HEIGHT),
        px(1).max(1),
        Color::hex(0x474747),
    );
    let style = |size: f32, color: Color| Style {
        family: &theme.font,
        size: size * scale as f32,
        color,
    };

    text.draw(
        &mut pm,
        view.time,
        px(PAD + 12),
        px(TIME_Y),
        None,
        &style(36.0, c.menu_text),
    );
    text.draw(
        &mut pm,
        view.date,
        px(PAD + 12),
        px(DATE_Y),
        None,
        &style(13.0, c.accent),
    );
    fill_rect(
        &mut pm,
        px(PAD),
        px(SEPARATOR_Y),
        px(WIDTH - 2 * PAD),
        px(1).max(1),
        Color::hex(0x474747),
    );
    text.draw(
        &mut pm,
        view.month_title,
        px(PAD + 12),
        px(MONTH_Y + 10),
        None,
        &style(14.0, c.menu_text),
    );

    for forward in [false, true] {
        let [x, y, w, h] = arrow_rect(forward).map(px);
        if view.arrow_hover == Some(forward) {
            fill_rect(&mut pm, x, y, w, h, c.menu_hover);
        }
        draw_chevron(&mut pm, [x, y, w, h], forward, scale, c.menu_text);
    }

    for (i, label) in view.weekdays.iter().enumerate() {
        let [x, _, w, _] = cell_rect(i).map(px);
        let st = style(theme.font_size, c.menu_text);
        let (tw, _) = text.measure(label, &st);
        text.draw(
            &mut pm,
            label,
            x + ((w as f32 - tw) / 2.0) as i32,
            px(WEEKDAYS_Y),
            None,
            &st,
        );
    }

    for (i, day) in view.days.iter().enumerate() {
        let [x, y, w, h] = cell_rect(i).map(px);
        if day.today {
            fill_rect(&mut pm, x + px(2), y + px(2), w - px(4), h - px(4), c.accent);
        } else if day.hover {
            stroke_rect(
                &mut pm,
                x + px(2),
                y + px(2),
                w - px(4),
                h - px(4),
                px(2).max(1),
                Color::hex(0x999999),
            );
        }
        let color = if day.in_month || day.today {
            c.menu_text
        } else {
            Color::hex(0x777777)
        };
        let st = style(theme.font_size, color);
        let (tw, th) = text.measure(&day.label, &st);
        text.draw(
            &mut pm,
            &day.label,
            x + ((w as f32 - tw) / 2.0) as i32,
            y + ((h as f32 - th) / 2.0) as i32,
            None,
            &st,
        );
    }
    pm
}

/// Seta fina para cima (`forward = false`) ou para baixo (`true`).
fn draw_chevron(pm: &mut Pixmap, area: [i32; 4], down: bool, scale: f64, color: Color) {
    let [x, y, w, h] = area;
    let s = scale as f32;
    let (cx, cy) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
    let dy = if down { 3.0 * s } else { -3.0 * s };
    let mut pb = PathBuilder::new();
    pb.move_to(cx - 6.0 * s, cy - dy);
    pb.line_to(cx, cy + dy);
    pb.line_to(cx + 6.0 * s, cy - dy);
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(sk(color));
    let stroke = Stroke {
        width: (1.5 * s).max(1.0),
        ..Stroke::default()
    };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn calendar_pixels() {
        let theme = Theme::default();
        let mut text = Text::new();
        let days: Vec<DayView> = (0..42)
            .map(|i| DayView {
                label: (i % 30 + 1).to_string(),
                in_month: i < 30,
                today: i == 15,
                hover: false,
            })
            .collect();
        let weekdays = ["Su", "Mo", "Tu", "We", "Th", "Fr", "Sa"];
        let view = CalendarView {
            time: "14:37:05",
            date: "Monday, November 16, 2026",
            month_title: "November 2026",
            weekdays: &weekdays,
            days: &days,
            arrow_hover: Some(true),
        };
        let pm = render_calendar(&mut text, &theme, 1.0, &view);
        assert_eq!((pm.width() as i32, pm.height() as i32), (WIDTH, HEIGHT));
        assert_eq!((WIDTH, HEIGHT), (360, 484));
        // Hoje (casa 15) com fundo azul.
        let [x, y, _, _] = cell_rect(15);
        assert_eq!(
            pixel(&pm, (x + 4) as u32, (y + 4) as u32),
            Some(Color::hex(0x0078D7))
        );
        // Seta do mês seguinte com o mouse em cima.
        let [ax, ay, _, _] = arrow_rect(true);
        assert_eq!(
            pixel(&pm, (ax + 2) as u32, (ay + 2) as u32),
            Some(Color::hex(0x3D3D3D))
        );
        // Fundo.
        assert_eq!(pixel(&pm, 200, 140), Some(Color::hex(0x1F1F1F)));
    }
}
