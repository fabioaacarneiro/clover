//! A seta do mouse na sessão de verdade (no modo janela quem desenha é o desktop por
//! baixo). O app pode pedir a seta dele (uma superfície, ex.: o "I" de texto) ou
//! escondê-la; senão, a seta do clover.

use clover_draw::cursor::{arrow, crosshair};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                surface::{WaylandSurfaceRenderElement, render_elements_from_surface_tree},
            },
            gles::GlesRenderer,
        },
    },
    input::pointer::{CursorImageStatus, CursorImageSurfaceData},
    utils::{Logical, Point, Rectangle, Scale, Transform},
    wayland::compositor::with_states,
};

use crate::render::CloverElement;
use crate::state::Clover;

/// A seta do clover já desenhada numa escala.
pub struct ArrowCache {
    scale: f64,
    /// É a cruz do recorte de tela (não a seta).
    cross: bool,
    buffer: MemoryRenderBuffer,
    size_px: (i32, i32),
    hotspot_px: (i32, i32),
}

impl Clover {
    /// Elementos da seta, na posição do mouse.
    pub fn cursor_elements(&mut self, renderer: &mut GlesRenderer, scale: f64) -> Vec<CloverElement> {
        let pointer = self.pointer_location;
        // Recorte de tela aberto: a cruz, qualquer que seja a seta pedida pelo app.
        if self.snip.is_some() {
            return self
                .arrow_element(renderer, pointer, scale, true)
                .into_iter()
                .collect();
        }
        match self.cursor_status.clone() {
            CursorImageStatus::Hidden => Vec::new(),
            CursorImageStatus::Surface(surface) => {
                let hotspot = with_states(&surface, |states| {
                    let Some(data) = states.data_map.get::<CursorImageSurfaceData>() else {
                        return Point::from((0, 0));
                    };
                    data.lock().map(|attrs| attrs.hotspot).unwrap_or_default()
                });
                let top_left = (pointer - hotspot.to_f64()).to_physical(scale).to_i32_round();
                let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                    render_elements_from_surface_tree(
                        renderer,
                        &surface,
                        top_left,
                        Scale::from(scale),
                        1.0,
                        Kind::Cursor,
                    );
                elements.into_iter().map(CloverElement::from).collect()
            }
            // Setas com nome (texto, redimensionar...) ainda usam a seta comum.
            CursorImageStatus::Named(_) => self
                .arrow_element(renderer, pointer, scale, false)
                .into_iter()
                .collect(),
        }
    }

    fn arrow_element(
        &mut self,
        renderer: &mut GlesRenderer,
        pointer: Point<f64, Logical>,
        scale: f64,
        cross: bool,
    ) -> Option<CloverElement> {
        let stale = self
            .arrow_cache
            .as_ref()
            .is_none_or(|c| c.scale != scale || c.cross != cross);
        if stale {
            let (pm, hotspot_px) = if cross { crosshair(scale) } else { arrow(scale) };
            let size_px = (pm.width() as i32, pm.height() as i32);
            let buffer = MemoryRenderBuffer::from_slice(
                pm.data(),
                Fourcc::Abgr8888,
                size_px,
                1,
                Transform::Normal,
                None,
            );
            self.arrow_cache = Some(ArrowCache {
                scale,
                cross,
                buffer,
                size_px,
                hotspot_px,
            });
        }
        let cache = self.arrow_cache.as_ref()?;
        let physical = pointer.to_physical(scale);
        let loc = (
            physical.x - cache.hotspot_px.0 as f64,
            physical.y - cache.hotspot_px.1 as f64,
        );
        let src = Rectangle::from_size((cache.size_px.0 as f64, cache.size_px.1 as f64).into());
        let logical_size = (
            (cache.size_px.0 as f64 / scale).round() as i32,
            (cache.size_px.1 as f64 / scale).round() as i32,
        );
        let element = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            loc,
            &cache.buffer,
            None,
            Some(src),
            Some(logical_size.into()),
            Kind::Cursor,
        );
        match element {
            Ok(e) => Some(e.into()),
            Err(e) => {
                tracing::warn!("cursor upload failed: {e:?}");
                None
            }
        }
    }
}
