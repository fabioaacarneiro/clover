//! Texto com `cosmic-text` (formatação de texto complexo, fontes do sistema via fontconfig).

use cosmic_text::{
    Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics, Shaping, SwashCache, Weight,
    Wrap,
};
use tiny_skia::Pixmap;

use crate::Color;

/// Fontes carregadas e cache dos glifos. Criar uma vez e reaproveitar
/// (carregar as fontes do sistema é a parte cara).
pub struct Text {
    fonts: FontSystem,
    cache: SwashCache,
    /// Medidas já feitas (texto, família, tamanho): os widgets medem os mesmos
    /// rótulos a cada quadro, e formatar texto é a parte cara.
    measures: std::collections::HashMap<(String, String, u32), (f32, f32)>,
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}

/// Como desenhar uma linha de texto.
#[derive(Clone, Copy, Debug)]
pub struct Style<'a> {
    /// Família (`sans-serif`, `serif`, `monospace` ou um nome). Terminada em
    /// `:bold` (`sans-serif:bold`), o texto sai em negrito (ver `bold`).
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
            measures: std::collections::HashMap::new(),
        }
    }

    fn buffer(&mut self, text: &str, style: &Style, max_w: Option<f32>) -> Buffer {
        let line_h = (style.size * 1.33).ceil();
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(style.size, line_h));
        buf.set_wrap(Wrap::None);
        buf.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        buf.set_size(max_w, Some(line_h));
        buf.set_text(text, &attrs_for(style.family), Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        buf
    }

    /// Largura e altura da linha, em pixels (guardadas: medir de novo é de graça).
    pub fn measure(&mut self, text: &str, style: &Style) -> (f32, f32) {
        let key = (text.to_string(), style.family.to_string(), style.size.to_bits());
        if let Some(size) = self.measures.get(&key) {
            return *size;
        }
        let buf = self.buffer(text, style, None);
        let w = buf.layout_runs().map(|r| r.line_w).fold(0.0, f32::max);
        let size = (w, buf.metrics().line_height);
        // Um teto, para não crescer sem fim (o terminal muda de título, por exemplo).
        if self.measures.len() > 4096 {
            self.measures.clear();
        }
        self.measures.insert(key, size);
        size
    }

    /// A linha como máscara de cobertura (o que `draw` pintaria, sem cor), com o
    /// topo da caixa em (0, 0): o desenhista da placa guarda uma por texto.
    pub fn mask(&mut self, text: &str, max_w: Option<f32>, style: &Style) -> GlyphMask {
        let mut buf = self.buffer(text, style, max_w);
        let clip_r = max_w.map(|m| m.ceil() as i32).unwrap_or(i32::MAX);
        let mut points = Vec::new();
        let white = cosmic_text::Color::rgb(255, 255, 255);
        buf.draw(&mut self.fonts, &mut self.cache, white, |gx, gy, gw, gh, col| {
            if col.a() == 0 {
                return;
            }
            for yy in 0..gh as i32 {
                for xx in 0..gw as i32 {
                    if gx + xx < clip_r {
                        points.push((gx + xx, gy + yy, col.a()));
                    }
                }
            }
        });
        mask_from_points(&points)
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

/// Fonte dos caracteres de uma grade (o terminal).
#[derive(Clone, Copy, Debug)]
pub struct CellFont<'a> {
    pub family: &'a str,
    /// Tamanho em pixels (já com a escala da tela).
    pub size: f32,
    /// Altura da célula em pixels.
    pub line_height: f32,
    pub bold: bool,
    pub italic: bool,
}

/// Um caractere desenhado sozinho, como máscara de cobertura (0 = nada, 255 =
/// cheio). O terminal guarda uma por caractere e pinta com a cor de cada célula.
#[derive(Clone, Debug, Default)]
pub struct GlyphMask {
    /// Onde a máscara começa, em relação ao canto de cima à esquerda da célula.
    pub left: i32,
    pub top: i32,
    pub width: usize,
    pub height: usize,
    /// Uma cobertura por pixel, linha por linha.
    pub coverage: Vec<u8>,
}

impl Text {
    fn cell_buffer(&mut self, text: &str, font: &CellFont) -> Buffer {
        let mut buf = Buffer::new(&mut self.fonts, Metrics::new(font.size, font.line_height));
        buf.set_wrap(Wrap::None);
        buf.set_size(None, Some(font.line_height));
        let weight = if font.bold { Weight::BOLD } else { Weight::NORMAL };
        let style = if font.italic {
            cosmic_text::Style::Italic
        } else {
            cosmic_text::Style::Normal
        };
        let attrs = Attrs::new()
            .family(family(font.family))
            .weight(weight)
            .style(style);
        buf.set_text(text, &attrs, Shaping::Advanced, None);
        buf.shape_until_scroll(&mut self.fonts, false);
        buf
    }

    /// Largura de uma célula (o avanço do "M" na fonte monoespaçada), em pixels.
    pub fn cell_width(&mut self, font: &CellFont) -> f32 {
        let buf = self.cell_buffer("M", font);
        let advance = buf
            .layout_runs()
            .find_map(|run| run.glyphs.first().map(|g| g.w))
            .unwrap_or(font.size * 0.6);
        advance.max(1.0)
    }

    /// Desenha um caractere numa máscara (posições relativas à célula).
    pub fn glyph_mask(&mut self, c: char, font: &CellFont) -> GlyphMask {
        self.text_mask(c.encode_utf8(&mut [0; 4]), font)
    }

    /// Desenha um texto inteiro numa máscara (a partir da primeira célula). Com a
    /// fonte formando o texto de uma vez, as ligaduras dela aparecem (`->` vira seta).
    pub fn text_mask(&mut self, text: &str, font: &CellFont) -> GlyphMask {
        let mut buf = self.cell_buffer(text, font);
        // Junta os pixels que o cosmic-text entrega (cada um com a sua cobertura).
        let mut points = Vec::new();
        let white = cosmic_text::Color::rgb(255, 255, 255);
        buf.draw(&mut self.fonts, &mut self.cache, white, |x, y, w, h, color| {
            if color.a() == 0 {
                return;
            }
            for yy in 0..h as i32 {
                for xx in 0..w as i32 {
                    points.push((x + xx, y + yy, color.a()));
                }
            }
        });
        mask_from_points(&points)
    }
}

/// Monta a máscara a partir de pixels soltos `(x, y, cobertura)`.
fn mask_from_points(points: &[(i32, i32, u8)]) -> GlyphMask {
    if points.is_empty() {
        return GlyphMask::default();
    }
    let left = points.iter().map(|p| p.0).min().unwrap_or(0);
    let top = points.iter().map(|p| p.1).min().unwrap_or(0);
    let right = points.iter().map(|p| p.0).max().unwrap_or(0);
    let bottom = points.iter().map(|p| p.1).max().unwrap_or(0);
    let width = (right - left + 1) as usize;
    let height = (bottom - top + 1) as usize;
    let mut coverage = vec![0u8; width * height];
    for &(x, y, alpha) in points {
        let i = (y - top) as usize * width + (x - left) as usize;
        coverage[i] = coverage[i].max(alpha);
    }
    GlyphMask {
        left,
        top,
        width,
        height,
        coverage,
    }
}

/// O nome da família no `config.lua` → a família do cosmic-text.
/// A família em negrito: `bold("sans-serif")` = `"sans-serif:bold"`.
pub fn bold(family: &str) -> String {
    format!("{family}:bold")
}

/// Os atributos do cosmic-text para uma família (com o `:bold` do fim, negrito).
fn attrs_for(name: &str) -> Attrs<'_> {
    match name.strip_suffix(":bold") {
        Some(base) => Attrs::new().family(family(base)).weight(Weight::BOLD),
        None => Attrs::new().family(family(name)),
    }
}

fn family(name: &str) -> Family<'_> {
    match name {
        "sans-serif" | "sans" => Family::SansSerif,
        "serif" => Family::Serif,
        "monospace" | "mono" => Family::Monospace,
        name => Family::Name(name),
    }
}

/// Mistura uma cor (não pré-multiplicada, alfa `a`) num pixel RGBA pré-multiplicado.
pub fn blend(data: &mut [u8], i: usize, r: u8, g: u8, b: u8, a: u32) {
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
    fn mascara_de_um_caractere() {
        let mut t = Text::new();
        let font = CellFont {
            family: "monospace",
            size: 16.0,
            line_height: 20.0,
            bold: false,
            italic: false,
        };
        let width = t.cell_width(&font);
        let mask = t.glyph_mask('M', &font);
        // Sem fontes instaladas não há o que desenhar.
        if mask.coverage.is_empty() {
            return;
        }
        assert!((6.0..14.0).contains(&width), "{width}");
        assert!(mask.top >= 0 && mask.top + (mask.height as i32) <= 20, "{mask:?}");
        assert!(mask.coverage.iter().any(|&a| a > 200));
        assert!(t.glyph_mask(' ', &font).coverage.is_empty());
    }

    #[test]
    fn draws_and_measures() {
        let mut t = Text::new();
        let style = Style {
            family: "sans-serif",
            size: 14.0,
            color: Color::hex(0xFFFFFF),
        };
        let (w, h) = t.measure("Hello clover", &style);
        // Sem nenhuma fonte instalada não há o que medir; nas máquinas de verdade há.
        if w == 0.0 {
            return;
        }
        assert!(w > 30.0 && h >= 14.0, "{w}x{h}");
        let mut pm = Pixmap::new(200, 30).unwrap();
        pm.fill(tiny_skia::Color::BLACK);
        t.draw(&mut pm, "Hello clover", 4, 4, None, &style);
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
