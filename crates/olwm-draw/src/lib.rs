//! Desenho do olwm: formas, texto e ícones no visual flat do Windows 10
//! (sem degradê, sem transparência, sem sombras — regra 7 do CONTEXT).
//!
//! Tudo é desenhado em software num [`Pixmap`] do `tiny-skia` (RGBA pré-multiplicado).

pub mod calendar;
pub mod cursor;
pub mod deco;
pub mod icons;
pub mod image;
pub mod panel;
pub mod start_menu;
pub mod switcher;
pub mod text;
pub mod wallpaper;

pub use olwm_config::Color;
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
