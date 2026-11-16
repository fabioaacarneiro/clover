//! O controle de volume do painel (Windows 10): clique no ícone do volume abre acima
//! dele; o trilho muda o volume (clique ou arrasto), o alto-falante liga/desliga o
//! mudo, a rodinha sobre o ícone ou o controle sobe/desce. Clique fora fecha.

use olwm_draw::panel::volume::{HEIGHT, MUTE, TRACK, WIDTH, render};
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
    utils::{Logical, Point, Rectangle, Transform},
};

use crate::render::OlwmElement;
use crate::state::Olwm;

pub struct VolumeFlyout {
    pub area: Rectangle<i32, Logical>,
    /// Arrastando o pegador.
    dragging: bool,
    mute_hover: bool,
    drawn: Option<(String, MemoryRenderBuffer, (i32, i32))>,
}

/// O volume (0.0–1.0) para um `x` (relativo ao controle) no trilho.
pub fn volume_at(x: f64) -> f32 {
    let (start, end) = (TRACK.0 as f64, TRACK.1 as f64);
    ((x - start) / (end - start)).clamp(0.0, 1.0) as f32
}

impl Olwm {
    pub fn toggle_volume_flyout(&mut self) {
        if self.volume_flyout.take().is_some() {
            self.dirty = true;
            return;
        }
        let work = self.work_area_at(self.pointer_location);
        let x = work.loc.x + work.size.w - WIDTH;
        let y = match self.config.panel.position {
            olwm_config::PanelPosition::Top => work.loc.y,
            _ => work.loc.y + work.size.h - HEIGHT,
        };
        let area = Rectangle::new((x, y).into(), (WIDTH, HEIGHT).into());
        self.volume_flyout = Some(VolumeFlyout {
            area,
            dragging: false,
            mute_hover: false,
            drawn: None,
        });
        self.dirty = true;
    }

    pub fn over_volume_flyout(&self, p: Point<f64, Logical>) -> bool {
        self.volume_flyout
            .as_ref()
            .is_some_and(|f| f.area.to_f64().contains(p))
    }

    /// Muda o volume (já mostra o novo; o `wpctl` roda em segundo plano).
    pub fn set_volume(&mut self, value: f32) {
        let muted = self.system.volume.map(|(_, m)| m).unwrap_or(false);
        self.system.volume = Some((value.clamp(0.0, 1.0), muted));
        std::thread::spawn(move || olwm_system::audio::set_volume(value));
        self.dirty = true;
    }

    fn toggle_mute(&mut self) {
        if let Some((value, muted)) = self.system.volume {
            self.system.volume = Some((value, !muted));
            std::thread::spawn(olwm_system::audio::toggle_mute);
            self.dirty = true;
        }
    }

    /// Rodinha: 5% por "clique" (para cima = mais alto).
    pub fn volume_scroll(&mut self, amount: f64) {
        let Some((value, _)) = self.system.volume else {
            return;
        };
        let step = if amount < 0.0 { 0.05 } else { -0.05 };
        self.set_volume(value + step);
    }

    /// Clique com o controle aberto. Fora dele, fecha.
    pub fn volume_flyout_press(&mut self, p: Point<f64, Logical>) {
        let Some(flyout) = self.volume_flyout.as_mut() else {
            return;
        };
        if !flyout.area.to_f64().contains(p) {
            self.volume_flyout = None;
            self.dirty = true;
            return;
        }
        let x = p.x - flyout.area.loc.x as f64;
        let y = p.y - flyout.area.loc.y as f64;
        let [mx, my, mw, mh] = MUTE;
        if x >= mx as f64 && x < (mx + mw) as f64 && y >= my as f64 && y < (my + mh) as f64 {
            self.toggle_mute();
        } else if x >= TRACK.0 as f64 - 8.0 {
            flyout.dragging = true;
            self.set_volume(volume_at(x));
        }
    }

    pub fn volume_flyout_release(&mut self) {
        if let Some(flyout) = self.volume_flyout.as_mut() {
            flyout.dragging = false;
        }
    }

    pub fn volume_flyout_motion(&mut self, p: Point<f64, Logical>) {
        let Some(flyout) = self.volume_flyout.as_mut() else {
            return;
        };
        let x = p.x - flyout.area.loc.x as f64;
        let y = p.y - flyout.area.loc.y as f64;
        let [mx, my, mw, mh] = MUTE;
        let hover = x >= mx as f64 && x < (mx + mw) as f64 && y >= my as f64 && y < (my + mh) as f64;
        if hover != flyout.mute_hover {
            flyout.mute_hover = hover;
            self.dirty = true;
        }
        if flyout.dragging {
            self.set_volume(volume_at(x));
        }
    }

    pub fn volume_flyout_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<OlwmElement>,
    ) {
        let (value, muted) = self.system.volume.unwrap_or((0.0, false));
        let percent = (value * 100.0).round().min(100.0) as u8;
        let Olwm {
            volume_flyout,
            text,
            config,
            theme_generation,
            ..
        } = self;
        let Some(flyout) = volume_flyout.as_mut() else {
            return;
        };
        let key = format!(
            "{scale}|{percent}|{muted}|{}|{theme_generation}",
            flyout.mute_hover
        );
        let fresh = matches!(&flyout.drawn, Some((k, _, _)) if *k == key);
        if !fresh {
            let pm = render(text, &config.theme, scale, percent, muted, flyout.mute_hover);
            let size_px = (pm.width() as i32, pm.height() as i32);
            let buffer = MemoryRenderBuffer::from_slice(
                pm.data(),
                Fourcc::Abgr8888,
                size_px,
                1,
                Transform::Normal,
                None,
            );
            flyout.drawn = Some((key, buffer, size_px));
        }
        let Some((_, buffer, size_px)) = &flyout.drawn else {
            return;
        };
        let src = Rectangle::from_size((size_px.0 as f64, size_px.1 as f64).into());
        let loc = flyout.area.loc.to_f64().to_physical(scale);
        let element = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            loc,
            buffer,
            None,
            Some(src),
            Some(flyout.area.size),
            Kind::Unspecified,
        );
        match element {
            Ok(e) => out.push(e.into()),
            Err(e) => tracing::warn!("volume flyout upload failed: {e:?}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn track_math() {
        assert_eq!(volume_at(0.0), 0.0);
        assert_eq!(volume_at(TRACK.0 as f64), 0.0);
        assert_eq!(volume_at(TRACK.1 as f64), 1.0);
        assert!((volume_at((TRACK.0 + TRACK.1) as f64 / 2.0) - 0.5).abs() < 0.01);
        assert_eq!(volume_at(1000.0), 1.0);
    }
}
