//! A lista do que desenhar (decisão D23): em vez de pintar pixels, a tela vira uma
//! lista de pedidos — retângulo aqui, texto ali, imagem acolá, "só dentro desta área"
//! (o recorte das partes que rolam). Quem desenha de verdade é a placa de vídeo (o
//! desenhista do `clover-ui`): retângulos direto, texto e máscaras guardados uma vez
//! numa textura e só copiados depois.
//!
//! `paint` desenha a mesma lista no processador: é o plano B (máquina sem placa,
//! `CLOVER_UI_SOFTWARE=1`) e o que os testes de pixel usam.
//!
//! Todas as posições são em pixels da janela.

use std::sync::Arc;

use crate::text::{GlyphMask, Style, Text, blend};
use crate::{Color, Pixmap, fill_rect};

/// Um pedido de desenho.
#[derive(Clone, Debug)]
pub enum Item {
    /// Retângulo cheio.
    Rect {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        color: Color,
    },
    /// Uma linha de texto com o topo da caixa em (x, y), cortada com "…" em `max_w`.
    Text {
        x: i32,
        y: i32,
        text: String,
        family: String,
        size: f32,
        color: Color,
        max_w: Option<f32>,
    },
    /// Uma imagem pronta (ícone, miniatura), em RGBA pré-multiplicado.
    Image {
        x: i32,
        y: i32,
        image: Arc<Pixmap>,
    },
    /// Uma máscara de cobertura pintada com uma cor (as letras do terminal). `key`
    /// identifica a máscara: o desenhista da placa guarda cada uma uma vez só.
    Mask {
        x: i32,
        y: i32,
        key: u64,
        mask: Arc<GlyphMask>,
        color: Color,
    },
    /// Daqui até o `ClipEnd`, só aparece o que cair dentro do retângulo.
    ClipStart {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    },
    ClipEnd,
}

/// A lista de um quadro, para uma área de `width × height` pixels.
#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub width: u32,
    pub height: u32,
    pub items: Vec<Item>,
}

impl DrawList {
    pub fn new(width: u32, height: u32) -> DrawList {
        DrawList {
            width,
            height,
            items: Vec::new(),
        }
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: Color) {
        if w > 0 && h > 0 && color.a > 0 {
            self.items.push(Item::Rect { x, y, w, h, color });
        }
    }

    /// Contorno de espessura `t` (quatro retângulos).
    pub fn stroke(&mut self, x: i32, y: i32, w: i32, h: i32, t: i32, color: Color) {
        self.rect(x, y, w, t, color);
        self.rect(x, y + h - t, w, t, color);
        self.rect(x, y + t, t, h - 2 * t, color);
        self.rect(x + w - t, y + t, t, h - 2 * t, color);
    }

    pub fn text(&mut self, x: i32, y: i32, text: &str, style: &Style, max_w: Option<f32>) {
        if text.is_empty() {
            return;
        }
        self.items.push(Item::Text {
            x,
            y,
            text: text.to_string(),
            family: style.family.to_string(),
            size: style.size,
            color: style.color,
            max_w,
        });
    }

    pub fn image(&mut self, x: i32, y: i32, image: Arc<Pixmap>) {
        self.items.push(Item::Image { x, y, image });
    }

    pub fn mask(&mut self, x: i32, y: i32, key: u64, mask: Arc<GlyphMask>, color: Color) {
        if mask.width > 0 && mask.height > 0 {
            self.items.push(Item::Mask {
                x,
                y,
                key,
                mask,
                color,
            });
        }
    }

    /// Um símbolo desenhado por código (traços, círculos) numa imagem `w × h` que vai
    /// para a lista em `(x, y)`; `draw` recebe a imagem vazia (posições a partir do
    /// canto dela). A placa guarda a imagem pelo conteúdo: rasteriza uma vez só.
    pub fn shape(&mut self, x: i32, y: i32, w: i32, h: i32, draw: impl FnOnce(&mut Pixmap)) {
        if let Some(mut pm) = Pixmap::new(w.max(1) as u32, h.max(1) as u32) {
            draw(&mut pm);
            self.image(x, y, Arc::new(pm));
        }
    }

    /// A lista desenhada numa imagem nova (testes e quem ainda precisa de pixels).
    pub fn to_pixmap(&self, text: &mut Text) -> Pixmap {
        let mut pm = Pixmap::new(self.width.max(1), self.height.max(1)).expect("tamanho válido");
        self.paint(&mut pm, text);
        pm
    }

    pub fn clip_start(&mut self, x: i32, y: i32, w: i32, h: i32) {
        self.items.push(Item::ClipStart { x, y, w, h });
    }

    pub fn clip_end(&mut self) {
        self.items.push(Item::ClipEnd);
    }

    /// Desenha a lista no processador (plano B e testes). Cada recorte é desenhado
    /// numa imagem à parte do tamanho dele e depois colado no lugar.
    pub fn paint(&self, target: &mut Pixmap, text: &mut Text) {
        // As camadas abertas: (imagem, onde ela começa na janela).
        let mut layers: Vec<(Pixmap, i32, i32)> = Vec::new();
        for item in &self.items {
            match item {
                Item::ClipStart { x, y, w, h } => {
                    let layer = Pixmap::new((*w).max(1) as u32, (*h).max(1) as u32);
                    let layer = layer.unwrap_or_else(|| Pixmap::new(1, 1).expect("1×1"));
                    layers.push((layer, *x, *y));
                }
                Item::ClipEnd => {
                    let Some((layer, x, y)) = layers.pop() else {
                        continue;
                    };
                    let (pm, ox, oy) = top_layer(target, &mut layers);
                    pm.draw_pixmap(
                        x - ox,
                        y - oy,
                        layer.as_ref(),
                        &Default::default(),
                        Default::default(),
                        None,
                    );
                }
                other => {
                    let (pm, ox, oy) = top_layer(target, &mut layers);
                    paint_item(pm, text, other, ox, oy);
                }
            }
        }
    }
}

/// A camada de cima (ou a imagem final) e onde ela começa na janela.
fn top_layer<'a>(target: &'a mut Pixmap, layers: &'a mut [(Pixmap, i32, i32)]) -> (&'a mut Pixmap, i32, i32) {
    match layers.last_mut() {
        Some((pm, x, y)) => (pm, *x, *y),
        None => (target, 0, 0),
    }
}

/// Um pedido desenhado numa imagem que começa em (ox, oy) da janela.
fn paint_item(pm: &mut Pixmap, text: &mut Text, item: &Item, ox: i32, oy: i32) {
    match item {
        Item::Rect { x, y, w, h, color } => fill_rect(pm, x - ox, y - oy, *w, *h, *color),
        Item::Text {
            x,
            y,
            text: content,
            family,
            size,
            color,
            max_w,
        } => {
            let style = Style {
                family,
                size: *size,
                color: *color,
            };
            text.draw(pm, content, x - ox, y - oy, *max_w, &style);
        }
        Item::Image { x, y, image } => pm.draw_pixmap(
            x - ox,
            y - oy,
            image.as_ref().as_ref(),
            &Default::default(),
            Default::default(),
            None,
        ),
        Item::Mask {
            x, y, mask, color, ..
        } => paint_mask(pm, mask, x - ox, y - oy, *color),
        Item::ClipStart { .. } | Item::ClipEnd => {}
    }
}

/// Pinta uma máscara de cobertura com uma cor (o canto da máscara fica em
/// `(x + mask.left, y + mask.top)`).
pub fn paint_mask(pm: &mut Pixmap, mask: &GlyphMask, x: i32, y: i32, color: Color) {
    let (pw, ph) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    for my in 0..mask.height {
        let py = y + mask.top + my as i32;
        if py < 0 || py >= ph {
            continue;
        }
        for mx in 0..mask.width {
            let px = x + mask.left + mx as i32;
            let coverage = mask.coverage[my * mask.width + mx] as u32;
            if px < 0 || px >= pw || coverage == 0 {
                continue;
            }
            let alpha = coverage * color.a as u32 / 255;
            blend(
                data,
                ((py * pw + px) * 4) as usize,
                color.r,
                color.g,
                color.b,
                alpha,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn retangulos_e_recorte() {
        let mut list = DrawList::new(20, 20);
        list.rect(0, 0, 20, 20, Color::hex(0x101010));
        // Dentro do recorte (5..10), um retângulo maior só aparece na parte de dentro.
        list.clip_start(5, 5, 5, 5);
        list.rect(0, 0, 20, 20, Color::hex(0xFF0000));
        list.clip_end();
        let mut pm = Pixmap::new(20, 20).unwrap();
        list.paint(&mut pm, &mut Text::new());
        assert_eq!(pixel(&pm, 7, 7), Some(Color::hex(0xFF0000)));
        assert_eq!(pixel(&pm, 2, 2), Some(Color::hex(0x101010)));
        assert_eq!(pixel(&pm, 12, 12), Some(Color::hex(0x101010)));
    }

    #[test]
    fn contorno_e_mascara() {
        let mut list = DrawList::new(10, 10);
        list.stroke(0, 0, 10, 10, 1, Color::hex(0x00FF00));
        let mask = GlyphMask {
            left: 1,
            top: 1,
            width: 1,
            height: 1,
            coverage: vec![255],
        };
        list.mask(4, 4, 1, Arc::new(mask), Color::hex(0x0000FF));
        let mut pm = Pixmap::new(10, 10).unwrap();
        list.paint(&mut pm, &mut Text::new());
        assert_eq!(pixel(&pm, 0, 5), Some(Color::hex(0x00FF00)));
        assert_eq!(pixel(&pm, 9, 9), Some(Color::hex(0x00FF00)));
        assert_eq!(pixel(&pm, 5, 5), Some(Color::hex(0x0000FF)));
        assert_eq!(pixel(&pm, 4, 4).unwrap().a, 0);
    }
}
