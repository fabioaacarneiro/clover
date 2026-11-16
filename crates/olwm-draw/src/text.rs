//! Texto com `cosmic-text` (formatação de texto complexo, fontes do sistema via fontconfig).

use cosmic_text::{
    Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics, Shaping, SwashCache, Wrap,
};
use tiny_skia::Pixmap;

use crate::Color;

/// Fontes carregadas e cache dos glifos. Criar uma vez e reaproveitar
/// (carregar as fontes do sistema é a parte cara).
pub struct Text {
    fonts: FontSystem,
    cache: SwashCache,
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}

/// Como desenhar uma linha de texto.
#[derive(Clone, Copy, Debug)]
pub struct Style<'a> {
    /// Família (`sans-serif`, `serif`, `monospace` ou um nome).
    pub family: &'a str,
    /// Tamanho em pixels (já com a escala da tela).
    pub size: f32,
    pub color: Color,
}

impl Text {
    pub fn new() -> Self {
        Self {
            fonts: FontSystem::new(),
            cache: SwashCache::new(),
        }
    }

    fn buffer(&mut self, text: &str, style: &Style, max_w: Option<f32>) -> Buffer {
        let line_h = (style.size * 1.33).ceil();
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(style.size, line_h));
        buf.set_wrap(Wrap::None);
        buf.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        buf.set_size(max_w, Some(line_h));
        let family = match style.family {
            "sans-serif" | "sans" => Family::SansSerif,
            "serif" => Family::Serif,
            "monospace" | "mono" => Family::Monospace,
            name => Family::Name(name),
        };
        buf.set_text(text, &Attrs::new().family(family), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        buf
    }

    /// Largura e altura da linha, em pixels.
    pub fn measure(&mut self, text: &str, style: &Style) -> (f32, f32) {
        let buf = self.buffer(text, style, None);
        let w = buf.layout_runs().map(|r| r.line_w).fold(0.0, f32::max);
        (w, buf.metrics().line_height)
    }

    /// Desenha uma linha com o topo da caixa em `(x, y)`, cortada com "…" se passar
    /// de `max_w`. Devolve a largura desenhada.
    pub fn draw(
        &mut self,
        pm: &mut Pixmap,
        text: &str,
        x: i32,
        y: i32,
        max_w: Option<f32>,
        style: &Style,
    ) -> f32 {
        let mut buf = self.buffer(text, style, max_w);
        let w = buf.layout_runs().map(|r| r.line_w).fold(0.0, f32::max);
        let c = style.color;
        let color = cosmic_text::Color::rgba(c.r, c.g, c.b, c.a);
        let (pw, ph) = (pm.width() as i32, pm.height() as i32);
        let clip_r = max_w.map(|m| x + m.ceil() as i32).unwrap_or(pw).min(pw);
        let data = pm.data_mut();
        buf.draw(&mut self.fonts, &mut self.cache, color, |gx, gy, gw, gh, col| {
            let a = col.a() as u32;
            if a == 0 {
                return;
            }
            for yy in 0..gh as i32 {
                let py = y + gy + yy;
                if py < 0 || py >= ph {
                    continue;
                }
                for xx in 0..gw as i32 {
                    let px = x + gx + xx;
                    if px < 0 || px >= clip_r {
                        continue;
                    }
                    blend(data, ((py * pw + px) * 4) as usize, col.r(), col.g(), col.b(), a);
                }
            }
        });
        w
    }
}

/// Mistura uma cor (não pré-multiplicada, alfa `a`) num pixel RGBA pré-multiplicado.
fn blend(data: &mut [u8], i: usize, r: u8, g: u8, b: u8, a: u32) {
    let inv = 255 - a;
    let mix = |src: u8, dst: u8| ((src as u32 * a + dst as u32 * inv + 127) / 255) as u8;
    data[i] = mix(r, data[i]);
    data[i + 1] = mix(g, data[i + 1]);
    data[i + 2] = mix(b, data[i + 2]);
    data[i + 3] = ((a * 255 + data[i + 3] as u32 * inv + 127) / 255) as u8;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blend_math() {
        let mut d = [0u8, 0, 0, 255];
        blend(&mut d, 0, 255, 255, 255, 255);
        assert_eq!(d, [255, 255, 255, 255]);
        let mut d = [0u8, 0, 0, 255];
        blend(&mut d, 0, 255, 0, 0, 128);
        assert_eq!(d[3], 255);
        assert!((127..=129).contains(&d[0]));
    }

    #[test]
    fn draws_and_measures() {
        let mut t = Text::new();
        let style = Style {
            family: "sans-serif",
            size: 14.0,
            color: Color::hex(0xFFFFFF),
        };
        let (w, h) = t.measure("Hello olwm", &style);
        // Sem nenhuma fonte instalada não há o que medir; nas máquinas de verdade há.
        if w == 0.0 {
            return;
        }
        assert!(w > 30.0 && h >= 14.0, "{w}x{h}");
        let mut pm = Pixmap::new(200, 30).unwrap();
        pm.fill(tiny_skia::Color::BLACK);
        t.draw(&mut pm, "Hello olwm", 4, 4, None, &style);
        assert!(pm.pixels().iter().any(|p| p.red() > 200), "texto não apareceu");
        // Cortado: nada desenhado depois do limite.
        let mut pm = Pixmap::new(200, 30).unwrap();
        pm.fill(tiny_skia::Color::BLACK);
        t.draw(
            &mut pm,
            "A very long window title that does not fit",
            0,
            4,
            Some(60.0),
            &style,
        );
        for y in 0..30 {
            for x in 61..200 {
                assert_eq!(pm.pixel(x, y).unwrap().red(), 0, "pixel em {x},{y}");
            }
        }
    }
}
