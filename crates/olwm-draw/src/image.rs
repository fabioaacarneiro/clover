//! Carregar imagens de ícones (PNG e SVG) já no tamanho certo.

use std::path::Path;

use tiny_skia::{FilterQuality, Pixmap, PixmapPaint, Transform};

/// Lê um ícone e devolve uma imagem quadrada de `size` pixels (proporção mantida,
/// centralizada). `None` se o arquivo não existir ou não der para ler.
pub fn load_icon(path: &Path, size: u32) -> Option<Pixmap> {
    let data = std::fs::read(path).ok()?;
    let is_svg = path.extension().and_then(|e| e.to_str()) == Some("svg");
    if is_svg {
        svg_icon(&data, size)
    } else {
        png_icon(&data, size)
    }
}

/// Miniatura de uma foto (JPEG ou PNG) para o gerenciador de arquivos: cabe num
/// quadrado de `size` pixels, sem esticar. Decodificar uma foto grande é lento: chamar
/// fora da thread da janela.
pub fn thumbnail(path: &Path, size: u32) -> Option<Pixmap> {
    let picture = crate::wallpaper::load_picture(path)?;
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    // Nunca aumenta uma imagem menor que a miniatura.
    let scale = (size as f32 / w.max(h)).min(1.0);
    let out_w = ((w * scale).round() as u32).max(1);
    let out_h = ((h * scale).round() as u32).max(1);
    let mut out = Pixmap::new(out_w, out_h)?;
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    out.draw_pixmap(
        0,
        0,
        picture.as_ref(),
        &paint,
        Transform::from_scale(scale, scale),
        None,
    );
    Some(out)
}

/// Uma imagem RGBA (pré-multiplicada, `width × height × 4` bytes) reduzida para
/// caber num quadrado de `size` pixels, sem esticar (nunca aumenta). Para os ícones
/// que os apps mandam em pixels (bandeja).
pub fn from_rgba(width: u32, height: u32, rgba: &[u8], size: u32) -> Option<Pixmap> {
    let image = Pixmap::from_vec(rgba.to_vec(), tiny_skia::IntSize::from_wh(width, height)?)?;
    let scale = (size as f32 / width.max(height) as f32).min(1.0);
    let out_w = ((width as f32 * scale).round() as u32).max(1);
    let out_h = ((height as f32 * scale).round() as u32).max(1);
    let mut out = Pixmap::new(out_w, out_h)?;
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    out.draw_pixmap(
        0,
        0,
        image.as_ref(),
        &paint,
        Transform::from_scale(scale, scale),
        None,
    );
    Some(out)
}

fn svg_icon(data: &[u8], size: u32) -> Option<Pixmap> {
    let tree = resvg::usvg::Tree::from_data(data, &resvg::usvg::Options::default()).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let scale = size as f32 / w.max(h);
    let mut out = Pixmap::new(size, size)?;
    let dx = (size as f32 - w * scale) / 2.0;
    let dy = (size as f32 - h * scale) / 2.0;
    let transform = Transform::from_scale(scale, scale).post_translate(dx, dy);
    resvg::render(&tree, transform, &mut out.as_mut());
    Some(out)
}

fn png_icon(data: &[u8], size: u32) -> Option<Pixmap> {
    let image = Pixmap::decode_png(data).ok()?;
    let (w, h) = (image.width() as f32, image.height() as f32);
    let scale = size as f32 / w.max(h);
    let mut out = Pixmap::new(size, size)?;
    let dx = (size as f32 - w * scale) / 2.0;
    let dy = (size as f32 - h * scale) / 2.0;
    let paint = PixmapPaint {
        quality: FilterQuality::Bicubic,
        ..PixmapPaint::default()
    };
    let transform = Transform::from_scale(scale, scale).post_translate(dx, dy);
    out.draw_pixmap(0, 0, image.as_ref(), &paint, transform, None);
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn svg_and_png() {
        let dir = tempfile::tempdir().unwrap();
        let svg = dir.path().join("a.svg");
        std::fs::write(
            &svg,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#ff0000"/></svg>"##,
        )
        .unwrap();
        let icon = load_icon(&svg, 24).unwrap();
        assert_eq!((icon.width(), icon.height()), (24, 24));
        assert_eq!(icon.pixel(12, 12).unwrap().red(), 255);

        // Um PNG 4×2 azul vira 24×24 com a imagem no meio (faixas transparentes).
        let mut small = Pixmap::new(4, 2).unwrap();
        small.fill(tiny_skia::Color::from_rgba8(0, 0, 255, 255));
        let png = dir.path().join("b.png");
        small.save_png(&png).unwrap();
        let icon = load_icon(&png, 24).unwrap();
        assert_eq!(icon.pixel(12, 12).unwrap().blue(), 255);
        assert_eq!(icon.pixel(12, 0).unwrap().alpha(), 0);

        assert!(load_icon(&dir.path().join("none.png"), 24).is_none());
    }

    #[test]
    fn miniatura_cabe_sem_esticar() {
        let dir = tempfile::tempdir().unwrap();
        let mut photo = Pixmap::new(400, 200).unwrap();
        photo.fill(tiny_skia::Color::from_rgba8(0, 200, 0, 255));
        let png = dir.path().join("foto.png");
        photo.save_png(&png).unwrap();
        let thumb = thumbnail(&png, 100).unwrap();
        assert_eq!((thumb.width(), thumb.height()), (100, 50));
        assert_eq!(thumb.pixel(50, 25).unwrap().green(), 200);
        // Pequena continua do tamanho dela.
        let thumb = thumbnail(&png, 1000).unwrap();
        assert_eq!((thumb.width(), thumb.height()), (400, 200));
    }

    #[test]
    fn imagem_em_pixels() {
        let red = [200u8, 0, 0, 255].repeat(32 * 32);
        let icon = from_rgba(32, 32, &red, 16).unwrap();
        assert_eq!((icon.width(), icon.height()), (16, 16));
        assert_eq!(icon.pixel(8, 8).unwrap().red(), 200);
        // Menor que o pedido: fica do tamanho dela.
        assert_eq!(from_rgba(32, 32, &red, 64).unwrap().width(), 32);
        assert!(from_rgba(4, 4, &[0; 3], 16).is_none());
    }
}
