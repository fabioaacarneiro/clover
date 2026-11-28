//! Papel de parede: abrir a imagem (JPEG ou PNG) e calcular onde ela fica em cada
//! modo do Windows 10: preencher, ajustar, esticar e centralizar.

use std::path::Path;

use clover_config::Fit;
use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

use crate::{Color, fill_rect};

/// Abre uma imagem qualquer (JPEG, PNG) como `Pixmap`. `None` se não der.
pub fn load_picture(path: &Path) -> Option<Pixmap> {
    let image = image::open(path).ok()?.to_rgba8();
    let (w, h) = image.dimensions();
    let mut data = image.into_raw();
    // O tiny-skia guarda as cores já multiplicadas pela transparência.
    for px in data.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a < 255 {
            for c in &mut px[..3] {
                *c = ((*c as u32 * a + 127) / 255) as u8;
            }
        }
    }
    Pixmap::from_vec(data, tiny_skia::IntSize::from_wh(w, h)?)
}

/// Onde a imagem (`image_w`×`image_h`) fica num alvo `target_w`×`target_h`:
/// devolve `(x, y, w, h)` em coordenadas do alvo (pode passar das bordas: o que
/// passar é cortado).
pub fn place(image_w: f64, image_h: f64, target_w: f64, target_h: f64, fit: Fit) -> (f64, f64, f64, f64) {
    let (w, h) = match fit {
        // Cobre tudo, cortando o que sobrar.
        Fit::Fill => {
            let s = (target_w / image_w).max(target_h / image_h);
            (image_w * s, image_h * s)
        }
        // Cabe inteira, com faixas da cor de fundo.
        Fit::Fit => {
            let s = (target_w / image_w).min(target_h / image_h);
            (image_w * s, image_h * s)
        }
        Fit::Stretch => (target_w, target_h),
        Fit::Center => (image_w, image_h),
    };
    ((target_w - w) / 2.0, (target_h - h) / 2.0, w, h)
}

/// Desenha o papel de parede de uma tela de `size` pixels: o fundo na cor `background`
/// e a imagem no retângulo `rect` (pixels, coordenadas da tela).
pub fn render_wallpaper(
    image: &Pixmap,
    size: (u32, u32),
    rect: (f64, f64, f64, f64),
    background: Color,
) -> Option<Pixmap> {
    let mut out = Pixmap::new(size.0.max(1), size.1.max(1))?;
    fill_rect(&mut out, 0, 0, size.0 as i32, size.1 as i32, background);
    let (x, y, w, h) = rect;
    let sx = (w / image.width() as f64) as f32;
    let sy = (h / image.height() as f64) as f32;
    let transform = Transform::from_scale(sx, sy).post_translate(x as f32, y as f32);
    let paint = PixmapPaint {
        quality: FilterQuality::Bilinear,
        ..PixmapPaint::default()
    };
    out.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn placement() {
        // Imagem 400×200 numa tela 1280×800.
        assert_eq!(
            place(400.0, 200.0, 1280.0, 800.0, Fit::Fill),
            (-160.0, 0.0, 1600.0, 800.0)
        );
        assert_eq!(
            place(400.0, 200.0, 1280.0, 800.0, Fit::Fit),
            (0.0, 80.0, 1280.0, 640.0)
        );
        assert_eq!(
            place(400.0, 200.0, 1280.0, 800.0, Fit::Stretch),
            (0.0, 0.0, 1280.0, 800.0)
        );
        assert_eq!(
            place(400.0, 200.0, 1280.0, 800.0, Fit::Center),
            (440.0, 300.0, 400.0, 200.0)
        );
    }

    #[test]
    fn load_and_draw() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.png");
        let mut img = Pixmap::new(4, 2).unwrap();
        crate::fill_rect(&mut img, 0, 0, 2, 2, Color::hex(0xAA0000));
        crate::fill_rect(&mut img, 2, 0, 2, 2, Color::hex(0x0000AA));
        img.save_png(&path).unwrap();
        let loaded = load_picture(&path).unwrap();
        assert_eq!((loaded.width(), loaded.height()), (4, 2));
        let out = render_wallpaper(&loaded, (40, 40), (0.0, 10.0, 40.0, 20.0), Color::hex(0x0063B1)).unwrap();
        assert_eq!(pixel(&out, 5, 20), Some(Color::hex(0xAA0000)));
        assert_eq!(pixel(&out, 35, 20), Some(Color::hex(0x0000AA)));
        assert_eq!(pixel(&out, 20, 2), Some(Color::hex(0x0063B1)));
        assert!(load_picture(&dir.path().join("nope.jpg")).is_none());
    }
}
