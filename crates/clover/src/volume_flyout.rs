//! O controle de volume do painel (Windows 10): clique no ícone do volume abre acima
//! dele; o trilho muda o volume (clique ou arrasto), o alto-falante liga/desliga o
//! mudo, a rodinha sobre o ícone ou o controle sobe/desce. Clique fora fecha.

use clover_draw::panel::volume::{HEIGHT, MUTE, TRACK, WIDTH, render};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use crate::popups::Popup;
use crate::render::CloverElement;
use crate::state::Clover;

pub struct VolumeFlyout {
    pub area: Rectangle<i32, Logical>,
    /// Arrastando o pegador.
    dragging: bool,
    mute_hover: bool,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

/// O volume (0.0–1.0) para um `x` (relativo ao controle) no trilho.
pub fn volume_at(x: f64) -> f32 {
    let (start, end) = (TRACK.0 as f64, TRACK.1 as f64);
    ((x - start) / (end - start)).clamp(0.0, 1.0) as f32
}

/// Quanto o volume muda para uma rolagem de `amount` (positivo = para baixo). Um
/// "clique" da rodinha rola 15 e vale 5%; o touchpad manda dezenas de passos pequenos,
/// que somam proporcionalmente (antes cada passo valia 5% e o volume disparava).
pub fn volume_step(amount: f64) -> f32 {
    let step = -amount / 15.0 * 0.05;
    step.clamp(-0.10, 0.10) as f32
}

impl Clover {
    /// O controle de volume, se for ele o painel aberto.
    fn volume_flyout_mut(&mut self) -> Option<&mut VolumeFlyout> {
        match self.popup.as_mut() {
            Some(Popup::Volume(flyout)) => Some(flyout),
            _ => None,
        }
    }

    pub fn toggle_volume_flyout(&mut self) {
        if self.volume_flyout_mut().is_some() {
            self.close_popups();
            return;
        }
        self.close_popups();
        let area = self.popup_area_at_right(WIDTH, HEIGHT);
        self.popup = Some(Popup::Volume(VolumeFlyout {
            area,
            dragging: false,
            mute_hover: false,
            drawn: None,
        }));
        self.dirty = true;
    }

    /// Muda o volume (já mostra o novo; o `wpctl` roda em segundo plano).
    pub fn set_volume(&mut self, value: f32) {
        let muted = self.system.volume.map(|(_, m)| m).unwrap_or(false);
        self.system.volume = Some((value.clamp(0.0, 1.0), muted));
        clover_system::audio::set_volume_in_background(value);
        self.dirty = true;
    }

    pub fn toggle_mute(&mut self) {
        if let Some((value, muted)) = self.system.volume {
            self.system.volume = Some((value, !muted));
            std::thread::spawn(clover_system::audio::toggle_mute);
            self.dirty = true;
        }
    }

    /// Rodinha: 5% por "clique" (para cima = mais alto).
    pub fn volume_scroll(&mut self, amount: f64) {
        let Some((value, _)) = self.system.volume else {
            return;
        };
        self.set_volume(value + volume_step(amount));
    }

    /// Clique dentro do controle aberto (o de fora quem trata é `popup_press`).
    pub fn volume_flyout_press(&mut self, p: Point<f64, Logical>, button: u32) {
        if button != crate::input::BTN_LEFT {
            return;
        }
        let Some(flyout) = self.volume_flyout_mut() else {
            return;
        };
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
        if let Some(flyout) = self.volume_flyout_mut() {
            flyout.dragging = false;
        }
    }

    pub fn volume_flyout_motion(&mut self, p: Point<f64, Logical>) {
        let Some(flyout) = self.volume_flyout_mut() else {
            return;
        };
        let x = p.x - flyout.area.loc.x as f64;
        let y = p.y - flyout.area.loc.y as f64;
        let [mx, my, mw, mh] = MUTE;
        let hover = x >= mx as f64 && x < (mx + mw) as f64 && y >= my as f64 && y < (my + mh) as f64;
        let hover_changed = hover != flyout.mute_hover;
        flyout.mute_hover = hover;
        let dragging = flyout.dragging;
        if hover_changed {
            self.dirty = true;
        }
        if dragging {
            self.set_volume(volume_at(x));
        }
    }

    pub fn volume_flyout_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let (value, muted) = self.system.volume.unwrap_or((0.0, false));
        let percent = (value * 100.0).round().min(100.0) as u8;
        let Clover {
            popup,
            text,
            config,
            theme_generation,
            ..
        } = self;
        let Some(Popup::Volume(flyout)) = popup.as_mut() else {
            return;
        };
        let key = format!(
            "{scale}|{percent}|{muted}|{}|{theme_generation}",
            flyout.mute_hover
        );
        let fresh = matches!(&flyout.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let pm = render(text, &config.theme, scale, percent, muted, flyout.mute_hover);
            flyout.drawn = Some((key, pm));
        }
        let Some((_, list)) = &flyout.drawn else {
            return;
        };
        let loc = flyout.area.loc;
        let list = list.clone();
        self.piece_elements(renderer, "volume", &list, loc, scale, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scroll_steps() {
        // Um clique da rodinha para cima: +5%; para baixo: -5%.
        assert!((volume_step(-15.0) - 0.05).abs() < 1e-6);
        assert!((volume_step(15.0) + 0.05).abs() < 1e-6);
        // Um passo pequeno do touchpad muda pouco.
        assert!(volume_step(1.5).abs() < 0.01);
        // Rolagem enorme num evento só: no máximo 10%.
        assert!((volume_step(-300.0) - 0.10).abs() < 1e-6);
    }

    #[test]
    fn track_math() {
        assert_eq!(volume_at(0.0), 0.0);
        assert_eq!(volume_at(TRACK.0 as f64), 0.0);
        assert_eq!(volume_at(TRACK.1 as f64), 1.0);
        assert!((volume_at((TRACK.0 + TRACK.1) as f64 / 2.0) - 0.5).abs() < 0.01);
        assert_eq!(volume_at(1000.0), 1.0);
    }
}
