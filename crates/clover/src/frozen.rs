//! A tela congelada: a imagem de cada monitor capturada num instante, guardada como
//! duas imagens prontas para desenhar, a normal e a escurecida (D28).
//!
//! Usada no "piscar" do Win+PrtSc (a tela escurece um instante) e no recorte de tela
//! (Win+Shift+S), que mostra a imagem escurecida com a área escolhida nas cores normais.
//! O escurecer é outra imagem (cada cor pela metade), não transparência (D7).

use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            },
            gles::GlesRenderer,
        },
    },
    utils::{Logical, Rectangle, Transform},
};

use crate::render::CloverElement;
use crate::screenshot::{OutputImage, darken};

/// Um monitor congelado.
pub struct FrozenOutput {
    /// Onde o monitor fica na área de trabalho (lógico).
    pub geometry: Rectangle<i32, Logical>,
    /// A imagem em pixels físicos.
    pub image: OutputImage,
    // A imagem normal é usada no recorte de tela (subetapa 18.3).
    #[allow(dead_code)]
    normal: MemoryRenderBuffer,
    dark: MemoryRenderBuffer,
}

/// Todos os monitores congelados.
pub struct FrozenScreen {
    pub outputs: Vec<FrozenOutput>,
}

impl FrozenScreen {
    /// Congela as imagens capturadas; `geometries` é a posição lógica de cada uma.
    pub fn new(images: Vec<OutputImage>, geometries: Vec<Rectangle<i32, Logical>>) -> FrozenScreen {
        let mut outputs = Vec::new();
        for (image, geometry) in images.into_iter().zip(geometries) {
            let size = (image.width, image.height);
            let normal = image_buffer(&image.rgba, size);
            let dark = image_buffer(&darken(&image.rgba), size);
            outputs.push(FrozenOutput {
                geometry,
                image,
                normal,
                dark,
            });
        }
        FrozenScreen { outputs }
    }

    /// A imagem escurecida de todos os monitores (cobre a tela inteira).
    pub fn dark_elements(&self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<CloverElement>) {
        for o in &self.outputs {
            let whole = Rectangle::from_size(o.geometry.size);
            push_piece(renderer, o, &o.dark, whole, scale, out);
        }
    }

    /// Um pedaço (lógico, na área de trabalho) nas cores normais, por cima do escuro.
    #[allow(dead_code)] // usado no recorte de tela (subetapa 18.3)
    pub fn normal_elements(
        &self,
        renderer: &mut GlesRenderer,
        area: Rectangle<i32, Logical>,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        for o in &self.outputs {
            let Some(inside) = area.intersection(o.geometry) else {
                continue;
            };
            let local = Rectangle::new(inside.loc - o.geometry.loc, inside.size);
            push_piece(renderer, o, &o.normal, local, scale, out);
        }
    }
}

/// Uma imagem RGBA pronta para o desenho do compositor.
fn image_buffer(rgba: &[u8], size: (i32, i32)) -> MemoryRenderBuffer {
    MemoryRenderBuffer::from_slice(rgba, Fourcc::Abgr8888, size, 1, Transform::Normal, None)
}

/// Desenha o pedaço `local` (lógico, relativo ao monitor) de uma imagem do monitor.
fn push_piece(
    renderer: &mut GlesRenderer,
    o: &FrozenOutput,
    buffer: &MemoryRenderBuffer,
    local: Rectangle<i32, Logical>,
    scale: f64,
    out: &mut Vec<CloverElement>,
) {
    // A imagem está em pixels físicos do monitor: o pedaço lógico vezes a escala dele.
    let image_scale = o.image.scale;
    let src = Rectangle::new(
        (local.loc.x as f64 * image_scale, local.loc.y as f64 * image_scale).into(),
        (
            local.size.w as f64 * image_scale,
            local.size.h as f64 * image_scale,
        )
            .into(),
    );
    let at = (o.geometry.loc + local.loc).to_f64().to_physical(scale);
    let element = MemoryRenderBufferRenderElement::from_buffer(
        renderer,
        at,
        buffer,
        None,
        Some(src),
        Some(local.size),
        Kind::Unspecified,
    );
    match element {
        Ok(e) => out.push(e.into()),
        Err(e) => tracing::warn!("frozen screen upload failed: {e:?}"),
    }
}
