//! Papel de parede, atrás de tudo (etapa 8). Modos do `config.lua`:
//! - `same`: a mesma imagem em cada monitor;
//! - `per_output`: uma imagem por monitor (`wallpaper.outputs`);
//! - `span`: uma imagem só, panorâmica, cobrindo todos os monitores juntos.
//!
//! Cada monitor tem a imagem já montada no tamanho dele (cache); só refaz quando o
//! config, o monitor ou a escala mudam.

use std::collections::HashMap;
use std::path::PathBuf;

use clover_config::{Fit, WallpaperMode};
use clover_draw::Pixmap;
use clover_draw::wallpaper::{load_picture, place, render_wallpaper};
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
    output::Output,
    utils::{Logical, Rectangle, Transform},
};

use crate::render::CloverElement;
use crate::state::Clover;

/// Imagens abertas (por caminho) e as telas já montadas (por monitor).
#[derive(Default)]
pub struct WallpaperCache {
    pictures: HashMap<PathBuf, Option<Pixmap>>,
    screens: HashMap<String, (String, MemoryRenderBuffer, (i32, i32))>,
}

/// `~/fotos/a.jpg` → `/home/voce/fotos/a.jpg`.
fn expand_home(path: &str) -> PathBuf {
    match (path.strip_prefix("~/"), std::env::var_os("HOME")) {
        (Some(rest), Some(home)) => PathBuf::from(home).join(rest),
        _ => PathBuf::from(path),
    }
}

impl Clover {
    /// Imagem, modo de encaixe e a área que a imagem cobre (coordenadas da área de
    /// trabalho inteira) para um monitor. `None` = só a cor de fundo.
    fn wallpaper_plan(
        &self,
        output: &Output,
        geometry: Rectangle<i32, Logical>,
    ) -> Option<(PathBuf, Fit, Rectangle<i32, Logical>)> {
        let cfg = &self.config.wallpaper;
        let (path, fit, target) = match cfg.mode {
            WallpaperMode::Same => (cfg.path.clone(), cfg.fit, geometry),
            WallpaperMode::PerOutput => match cfg.outputs.get(&output.name()) {
                Some(entry) => (entry.path.clone(), entry.fit.unwrap_or(cfg.fit), geometry),
                None => (cfg.path.clone(), cfg.fit, geometry),
            },
            WallpaperMode::Span => {
                // A área que junta todos os monitores.
                let all = self.space.outputs().filter_map(|o| self.space.output_geometry(o));
                let bounds = all.reduce(|a, b| a.merge(b)).unwrap_or(geometry);
                (cfg.path.clone(), cfg.fit, bounds)
            }
        };
        if path.is_empty() {
            return None;
        }
        Some((expand_home(&path), fit, target))
    }

    /// A imagem aberta (com cache; um arquivo ruim é lembrado como "nenhuma").
    fn picture(&mut self, path: &PathBuf) -> Option<Pixmap> {
        if !self.wallpaper.pictures.contains_key(path) {
            let picture = load_picture(path);
            if picture.is_none() {
                tracing::warn!("wallpaper: cannot open {}", path.display());
            }
            self.wallpaper.pictures.insert(path.clone(), picture);
        }
        self.wallpaper.pictures.get(path).cloned().flatten()
    }

    /// Esquece as imagens (o config mudou: a mesma imagem pode ter sido trocada).
    pub fn forget_wallpapers(&mut self) {
        self.wallpaper = WallpaperCache::default();
    }

    /// O papel de parede de cada monitor (vai no fim da lista: atrás de tudo).
    pub fn wallpaper_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        for output in outputs {
            let Some(geometry) = self.space.output_geometry(&output) else {
                continue;
            };
            let Some((path, fit, target)) = self.wallpaper_plan(&output, geometry) else {
                continue;
            };
            let name = output.name();
            let key = format!(
                "{}|{fit:?}|{target:?}|{geometry:?}|{scale}|{}",
                path.display(),
                self.theme_generation
            );
            let fresh = self
                .wallpaper
                .screens
                .get(&name)
                .is_some_and(|(k, _, _)| *k == key);
            if !fresh {
                let Some(picture) = self.picture(&path) else {
                    continue;
                };
                // Onde a imagem fica na área alvo, em pixels da tela deste monitor.
                let (x, y, w, h) = place(
                    picture.width() as f64,
                    picture.height() as f64,
                    target.size.w as f64,
                    target.size.h as f64,
                    fit,
                );
                let offset_x = (target.loc.x - geometry.loc.x) as f64;
                let offset_y = (target.loc.y - geometry.loc.y) as f64;
                let rect = (
                    (x + offset_x) * scale,
                    (y + offset_y) * scale,
                    w * scale,
                    h * scale,
                );
                let size = (
                    (geometry.size.w as f64 * scale).round() as u32,
                    (geometry.size.h as f64 * scale).round() as u32,
                );
                let background = self.config.theme.colors.desktop;
                let Some(pm) = render_wallpaper(&picture, size, rect, background) else {
                    continue;
                };
                let size_px = (pm.width() as i32, pm.height() as i32);
                let buffer = MemoryRenderBuffer::from_slice(
                    pm.data(),
                    Fourcc::Abgr8888,
                    size_px,
                    1,
                    Transform::Normal,
                    None,
                );
                self.wallpaper
                    .screens
                    .insert(name.clone(), (key, buffer, size_px));
            }
            let Some((_, buffer, size_px)) = self.wallpaper.screens.get(&name) else {
                continue;
            };
            let src = Rectangle::from_size((size_px.0 as f64, size_px.1 as f64).into());
            let element = MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                geometry.loc.to_f64().to_physical(scale),
                buffer,
                None,
                Some(src),
                Some(geometry.size),
                Kind::Unspecified,
            );
            match element {
                Ok(e) => out.push(e.into()),
                Err(e) => tracing::warn!("wallpaper upload failed: {e:?}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home() {
        let home = std::env::var("HOME").unwrap_or_default();
        assert_eq!(expand_home("~/a.jpg"), PathBuf::from(home).join("a.jpg"));
        assert_eq!(expand_home("/x/a.jpg"), PathBuf::from("/x/a.jpg"));
    }
}
