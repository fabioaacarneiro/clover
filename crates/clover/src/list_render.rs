//! As peças desenhadas pelo compositor (barras de título, painel, menus...) pela
//! placa de vídeo (decisão D23). O `clover-draw` descreve cada peça numa lista
//! (`DrawList`); aqui a lista vira elementos de desenho do Smithay:
//! - retângulo → retângulo de cor sólida (a placa pinta direto, nada no processador);
//! - texto e máscara → uma textura com o texto já na cor, criada **uma vez** e
//!   guardada (achada de novo pelo conteúdo);
//! - imagem (ícone, símbolo) → uma textura guardada pelo conteúdo.
//!
//! Cada elemento tem um identificador que não muda entre quadros: assim o
//! compositor só redesenha na tela o que mudou de verdade.
//!
//! `PieceTexture` é um elemento próprio (como os do Smithay) que desenha uma textura
//! exatamente na posição e no tamanho em pixels: os prontos do Smithay medem em
//! pontos lógicos e arredondam, o que borraria o texto em escalas como 1,25.

use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::hash::{Hash, Hasher};

use clover_draw::Color;
use clover_draw::draw_list::{DrawList, Item};
use clover_draw::text::{GlyphMask, Style, Text};
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::element::solid::SolidColorRenderElement;
use smithay::backend::renderer::element::{Element, Id, Kind, RenderElement};
use smithay::backend::renderer::gles::{GlesError, GlesFrame, GlesRenderer, GlesTexture};
use smithay::backend::renderer::utils::CommitCounter;
use smithay::backend::renderer::{Frame, ImportMem};
use smithay::utils::{Buffer, Physical, Point, Rectangle, Scale, Transform};

use crate::render::CloverElement;

/// Texturas sem uso por tantos quadros saem da placa.
const TEXTURE_LIFETIME: u64 = 600;

/// Uma textura desenhada num retângulo exato da tela.
#[derive(Clone, Debug)]
pub struct PieceTexture {
    id: Id,
    texture: GlesTexture,
    size: (i32, i32),
    geometry: Rectangle<i32, Physical>,
}

impl Element for PieceTexture {
    fn id(&self) -> &Id {
        &self.id
    }

    /// O conteúdo de uma textura nunca muda (outro conteúdo = outra textura).
    fn current_commit(&self) -> CommitCounter {
        CommitCounter::default()
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        Rectangle::from_size((self.size.0 as f64, self.size.1 as f64).into())
    }

    fn geometry(&self, _scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.geometry
    }
}

impl RenderElement<GlesRenderer> for PieceTexture {
    fn draw(
        &self,
        frame: &mut GlesFrame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
    ) -> Result<(), GlesError> {
        // A versão do `Frame` (a do `GlesFrame` pede também um programa de desenho).
        Frame::render_texture_from_to(
            frame,
            &self.texture,
            src,
            dst,
            damage,
            opaque_regions,
            Transform::Normal,
            1.0,
        )
    }
}

/// Um retângulo de cor sólida já mostrado (o mesmo identificador quadro a quadro).
struct RectState {
    id: Id,
    commit: CommitCounter,
    color: Color,
}

/// Uma textura guardada: onde ela começa em relação ao ponto pedido e quando foi
/// usada por último.
struct TextureState {
    id: Id,
    texture: GlesTexture,
    size: (i32, i32),
    left: i32,
    top: i32,
    last_used: u64,
}

/// O que fica guardado entre quadros.
#[derive(Default)]
pub struct ListCache {
    /// Por (peça, número do retângulo na lista).
    rects: HashMap<(String, usize), RectState>,
    textures: HashMap<u64, TextureState>,
    frame: u64,
}

impl crate::state::Clover {
    /// Os elementos de uma peça (descrita em `list`, em pixels) com o canto em `loc`
    /// (pontos lógicos da área de trabalho). `piece` diferencia as peças.
    pub fn piece_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        piece: &str,
        list: &DrawList,
        loc: Point<i32, smithay::utils::Logical>,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let origin = loc.to_physical_precise_round(Scale::from(scale));
        let crate::state::Clover { list_cache, text, .. } = self;
        list_cache.elements(renderer, text, piece, list, origin, out);
    }
}

impl ListCache {
    /// Começo de um quadro: conta o quadro e tira da placa o que ficou sem uso.
    pub fn next_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.textures
            .retain(|_, texture| frame - texture.last_used <= TEXTURE_LIFETIME);
    }

    /// Os elementos de uma lista (da frente para o fundo, como o Smithay quer), com o
    /// canto da peça em `origin` (pixels da área de trabalho). `piece` diferencia as
    /// peças ("painel HDMI-A-1", "barra da janela 7"...).
    pub fn elements(
        &mut self,
        renderer: &mut GlesRenderer,
        text: &mut Text,
        piece: &str,
        list: &DrawList,
        origin: Point<i32, Physical>,
        out: &mut Vec<CloverElement>,
    ) {
        // A lista vem do fundo para a frente; o Smithay quer o contrário.
        let mut back_to_front: Vec<CloverElement> = Vec::new();
        let mut rect_number = 0;
        for item in &list.items {
            match item {
                Item::Rect { x, y, w, h, color } => {
                    let geometry = Rectangle::new((origin.x + x, origin.y + y).into(), (*w, *h).into());
                    let element = self.rect(piece, rect_number, geometry, *color);
                    rect_number += 1;
                    back_to_front.push(element.into());
                }
                Item::Text {
                    x,
                    y,
                    text: content,
                    family,
                    size,
                    color,
                    max_w,
                } => {
                    let key = text_key(content, family, *size, *max_w, *color);
                    let style = Style {
                        family,
                        size: *size,
                        color: *color,
                    };
                    let made = self.texture(renderer, key, || {
                        Some(TextureSource::Mask(text.mask(content, *max_w, &style), *color))
                    });
                    if let Some(element) = made.map(|t| t.at(origin, *x, *y)) {
                        back_to_front.push(element.into());
                    }
                }
                Item::Mask {
                    x,
                    y,
                    key,
                    mask,
                    color,
                } => {
                    let key = mask_key(*key, *color);
                    let made = self.texture(renderer, key, || {
                        Some(TextureSource::Mask((**mask).clone(), *color))
                    });
                    if let Some(element) = made.map(|t| t.at(origin, *x, *y)) {
                        back_to_front.push(element.into());
                    }
                }
                Item::Image { x, y, image } => {
                    let key = image_key(image);
                    let made = self.texture(renderer, key, || Some(TextureSource::Image(image.as_ref())));
                    if let Some(element) = made.map(|t| t.at(origin, *x, *y)) {
                        back_to_front.push(element.into());
                    }
                }
                // As peças do compositor não usam recortes.
                Item::ClipStart { .. } | Item::ClipEnd => {}
            }
        }
        out.extend(back_to_front.into_iter().rev());
    }

    /// O retângulo número `number` da peça (o identificador fica; a cor nova conta
    /// como mudança).
    fn rect(
        &mut self,
        piece: &str,
        number: usize,
        geometry: Rectangle<i32, Physical>,
        color: Color,
    ) -> SolidColorRenderElement {
        let state = self
            .rects
            .entry((piece.to_string(), number))
            .or_insert_with(|| RectState {
                id: Id::new(),
                commit: CommitCounter::default(),
                color,
            });
        if state.color != color {
            state.color = color;
            state.commit.increment();
        }
        SolidColorRenderElement::new(
            state.id.clone(),
            geometry,
            state.commit,
            color.to_f32(),
            Kind::Unspecified,
        )
    }

    /// A textura `key` (criada por `make` na primeira vez).
    fn texture<'a>(
        &mut self,
        renderer: &mut GlesRenderer,
        key: u64,
        make: impl FnOnce() -> Option<TextureSource<'a>>,
    ) -> Option<&TextureState> {
        let frame = self.frame;
        let state = match self.textures.entry(key) {
            Entry::Occupied(found) => found.into_mut(),
            Entry::Vacant(spot) => {
                // Primeira vez: rasteriza e manda para a placa.
                let pixels = make()?.pixels()?;
                let texture = renderer
                    .import_memory(&pixels.bytes, Fourcc::Abgr8888, pixels.size.into(), false)
                    .map_err(|e| tracing::warn!("texture upload failed: {e:?}"))
                    .ok()?;
                spot.insert(TextureState {
                    id: Id::new(),
                    texture,
                    size: pixels.size,
                    left: pixels.left,
                    top: pixels.top,
                    last_used: frame,
                })
            }
        };
        state.last_used = frame;
        Some(state)
    }
}

impl TextureState {
    /// O elemento desta textura com o ponto de referência em `origin + (x, y)`.
    fn at(&self, origin: Point<i32, Physical>, x: i32, y: i32) -> PieceTexture {
        let location = (origin.x + x + self.left, origin.y + y + self.top);
        PieceTexture {
            id: self.id.clone(),
            texture: self.texture.clone(),
            size: self.size,
            geometry: Rectangle::new(location.into(), self.size.into()),
        }
    }
}

/// De onde sai o conteúdo de uma textura nova.
enum TextureSource<'a> {
    /// Uma máscara de cobertura e a cor com que ela vira pixels.
    Mask(GlyphMask, Color),
    Image(&'a clover_draw::Pixmap),
}

/// Os pixels de uma textura nova.
struct Pixels {
    /// RGBA pré-multiplicado (o `Abgr8888` do DRM).
    bytes: Vec<u8>,
    size: (i32, i32),
    /// Onde a textura começa em relação ao ponto pedido.
    left: i32,
    top: i32,
}

impl TextureSource<'_> {
    /// Os pixels prontos. `None` se a textura for vazia.
    fn pixels(self) -> Option<Pixels> {
        match self {
            TextureSource::Mask(mask, color) => {
                if mask.width == 0 || mask.height == 0 {
                    return None;
                }
                Some(Pixels {
                    bytes: tint(&mask, color),
                    size: (mask.width as i32, mask.height as i32),
                    left: mask.left,
                    top: mask.top,
                })
            }
            TextureSource::Image(image) => Some(Pixels {
                bytes: image.data().to_vec(),
                size: (image.width() as i32, image.height() as i32),
                left: 0,
                top: 0,
            }),
        }
    }
}

/// Uma máscara de cobertura pintada com uma cor (RGBA pré-multiplicado).
pub fn tint(mask: &GlyphMask, color: Color) -> Vec<u8> {
    let mut out = Vec::with_capacity(mask.coverage.len() * 4);
    for &coverage in &mask.coverage {
        let alpha = coverage as u32 * color.a as u32 / 255;
        let premultiply = |c: u8| (c as u32 * alpha / 255) as u8;
        out.extend_from_slice(&[
            premultiply(color.r),
            premultiply(color.g),
            premultiply(color.b),
            alpha as u8,
        ]);
    }
    out
}

fn text_key(text: &str, family: &str, size: f32, max_w: Option<f32>, color: Color) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ("text", text, family, size.to_bits(), max_w.map(f32::to_bits)).hash(&mut hasher);
    (color.r, color.g, color.b, color.a).hash(&mut hasher);
    hasher.finish()
}

fn mask_key(key: u64, color: Color) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ("mask", key, color.r, color.g, color.b, color.a).hash(&mut hasher);
    hasher.finish()
}

fn image_key(image: &clover_draw::Pixmap) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ("image", image.width(), image.height(), image.data()).hash(&mut hasher);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mascara_pintada() {
        let mask = GlyphMask {
            left: 0,
            top: 0,
            width: 2,
            height: 1,
            coverage: vec![255, 128],
        };
        let pixels = tint(&mask, Color::hex(0xFF0000));
        assert_eq!(&pixels[..4], &[255, 0, 0, 255]);
        // Meia cobertura: a cor e a transparência pela metade (pré-multiplicado).
        assert_eq!(&pixels[4..], &[128, 0, 0, 128]);
    }

    #[test]
    fn chaves_mudam_com_a_cor() {
        let red = text_key("a", "sans", 12.0, None, Color::hex(0xFF0000));
        let blue = text_key("a", "sans", 12.0, None, Color::hex(0x0000FF));
        assert_ne!(red, blue);
        assert_eq!(red, text_key("a", "sans", 12.0, None, Color::hex(0xFF0000)));
    }
}
