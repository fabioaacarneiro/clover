//! Gera um PNG com as barras de título em todos os estados (conferência visual).
//! Uso: cargo run -p clover-draw --example titlebars -- saida.png

use clover_config::Theme;
use clover_draw::deco::{Button, TitleState, render_titlebar};
use clover_draw::text::Text;
use clover_draw::{Color, Pixmap, fill_rect};

/// (título, ativa, maximizada, mouse em cima, apertado)
type Case<'a> = (&'a str, bool, bool, Option<Button>, Option<Button>);

fn main() {
    let out = std::env::args().nth(1).unwrap_or_else(|| "titlebars.png".into());
    let theme = Theme::default();
    let mut text = Text::new();
    let w = 520;
    let states: [Case; 6] = [
        ("Active window", true, false, None, None),
        ("Hover on close", true, false, Some(Button::Close), None),
        ("Hover on maximize", true, false, Some(Button::Maximize), None),
        ("Pressed minimize", true, false, None, Some(Button::Minimize)),
        ("Maximized (restore icon)", true, true, None, None),
        (
            "Inactive window with a very long title that gets cut with an ellipsis",
            false,
            false,
            None,
            None,
        ),
    ];
    let gap = 10;
    let mut pm = Pixmap::new(w as u32 + 20, ((30 + gap) * states.len() as i32 + gap) as u32).unwrap();
    let h = pm.height() as i32;
    fill_rect(&mut pm, 0, 0, w + 20, h, Color::hex(0x0063B1));
    for (i, (title, active, maximized, hover, pressed)) in states.into_iter().enumerate() {
        let st = TitleState {
            title,
            active,
            maximized,
            hover,
            pressed,
        };
        let bar = render_titlebar(&mut text, &theme, w, 1.0, &st).to_pixmap(&mut text);
        pm.draw_pixmap(
            10,
            gap + i as i32 * (30 + gap),
            bar.as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
    pm.save_png(&out).unwrap();
    println!("{out}");
}
