//! Desenho do clover: formas, texto e ícones no visual flat do Windows 10
//! (sem degradê, sem transparência, sem sombras — regra 7 do CONTEXT).
//!
//! Os apps descrevem a tela numa [`draw_list::DrawList`] (a placa de vídeo desenha,
//! decisão D23); o desenho em software num [`Pixmap`] do `tiny-skia` (RGBA
//! pré-multiplicado) fica para o plano B, os testes e as peças do compositor.

pub mod calendar;
pub mod cursor;
pub mod deco;
pub mod draw_list;
pub mod file_icons;
pub mod icons;
pub mod image;
pub mod indicators;
pub mod lock;
pub mod menu;
pub mod osd;
pub mod panel;
pub mod settings_icons;
pub mod snip;
pub mod start_menu;
pub mod switcher;
pub mod text;
pub mod tool_icons;
pub mod wallpaper;

pub use clover_config::Color;
pub use tiny_skia::{IntSize, Pixmap};

/// Cor do `tiny-skia` a partir da cor do tema.
pub fn sk(c: Color) -> tiny_skia::Color {
    tiny_skia::Color::from_rgba8(c.r, c.g, c.b, c.a)
}

/// Preenche um retângulo alinhado aos pixels (sem antisserrilhado: bordas vivas).
pub fn fill_rect(pm: &mut Pixmap, x: i32, y: i32, w: i32, h: i32, c: Color) {
    let Some(r) = tiny_skia::Rect::from_xywh(x as f32, y as f32, w.max(0) as f32, h.max(0) as f32) else {
        return;
    };
    let mut paint = tiny_skia::Paint::default();
    paint.set_color(sk(c));
    paint.anti_alias = false;
    pm.fill_rect(r, &paint, tiny_skia::Transform::identity(), None);
}

/// Contorno de `t` pixels por dentro do retângulo.
pub fn stroke_rect(pm: &mut Pixmap, x: i32, y: i32, w: i32, h: i32, t: i32, c: Color) {
    fill_rect(pm, x, y, w, t, c);
    fill_rect(pm, x, y + h - t, w, t, c);
    fill_rect(pm, x, y + t, t, h - 2 * t, c);
    fill_rect(pm, x + w - t, y + t, t, h - 2 * t, c);
}

/// Círculo cheio (com antisserrilhado), centro `(cx, cy)` e raio `r` em pixels.
pub fn fill_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, c: Color) {
    let Some(path) = tiny_skia::PathBuilder::from_circle(cx, cy, r) else {
        return;
    };
    let mut paint = tiny_skia::Paint {
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    paint.set_color(sk(c));
    pm.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::identity(),
        None,
    );
}

/// Contorno de círculo de espessura `t`.
pub fn stroke_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, t: f32, c: Color) {
    let Some(path) = tiny_skia::PathBuilder::from_circle(cx, cy, r - t / 2.0) else {
        return;
    };
    let mut paint = tiny_skia::Paint {
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    paint.set_color(sk(c));
    let stroke = tiny_skia::Stroke {
        width: t,
        ..tiny_skia::Stroke::default()
    };
    pm.stroke_path(&path, &paint, &stroke, tiny_skia::Transform::identity(), None);
}

/// Pílula (retângulo com as pontas redondas), cheia ou só o contorno (`t > 0`).
pub fn pill(pm: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, t: f32, c: Color) {
    let r = h / 2.0;
    let inset = t / 2.0;
    let (x, y, w, h, r) = (x + inset, y + inset, w - t, h - t, r - inset);
    let mut pb = tiny_skia::PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.quad_to(x + w, y, x + w, y + r);
    pb.quad_to(x + w, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.quad_to(x, y + h, x, y + r);
    pb.quad_to(x, y, x + r, y);
    pb.close();
    let Some(path) = pb.finish() else { return };
    let mut paint = tiny_skia::Paint {
        anti_alias: true,
        ..tiny_skia::Paint::default()
    };
    paint.set_color(sk(c));
    if t > 0.0 {
        let stroke = tiny_skia::Stroke {
            width: t,
            ..tiny_skia::Stroke::default()
        };
        pm.stroke_path(&path, &paint, &stroke, tiny_skia::Transform::identity(), None);
    } else {
        pm.fill_path(
            &path,
            &paint,
            tiny_skia::FillRule::Winding,
            tiny_skia::Transform::identity(),
            None,
        );
    }
}

/// Cor de um pixel (para testes e conferências), já sem a pré-multiplicação.
pub fn pixel(pm: &Pixmap, x: u32, y: u32) -> Option<Color> {
    let p = pm.pixel(x, y)?.demultiply();
    Some(Color {
        r: p.red(),
        g: p.green(),
        b: p.blue(),
        a: p.alpha(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rects_are_crisp() {
        let mut pm = Pixmap::new(10, 10).unwrap();
        stroke_rect(&mut pm, 0, 0, 10, 10, 1, Color::hex(0xFF0000));
        assert_eq!(pixel(&pm, 0, 0), Some(Color::hex(0xFF0000)));
        assert_eq!(pixel(&pm, 9, 9), Some(Color::hex(0xFF0000)));
        assert_eq!(pixel(&pm, 1, 1).unwrap().a, 0);
        fill_rect(&mut pm, 2, 2, 3, 3, Color::hex(0x00FF00));
        assert_eq!(pixel(&pm, 4, 4), Some(Color::hex(0x00FF00)));
        assert_eq!(pixel(&pm, 5, 5).unwrap().a, 0);
    }
}
