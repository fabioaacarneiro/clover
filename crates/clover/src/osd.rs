//! O aviso na tela (OSD) das teclas de volume e de brilho, como o do Windows 10: um
//! retângulo no canto de cima à esquerda do monitor do mouse, que some 2 s depois da
//! última mudança (de uma vez, sem animação). O desenho fica em `clover-draw::osd`.
//!
//! Só existe um aviso: uma tecla de brilho com o aviso do volume à vista troca o
//! conteúdo e recomeça os 2 s. Ele não recebe cliques (não entra em `surface_under`).

use std::time::{Duration, Instant};

use clover_draw::osd::{OsdKind, osd_position, render};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    reexports::calloop::timer::{TimeoutAction, Timer},
    utils::{Logical, Point},
};

use crate::render::CloverElement;
use crate::state::Clover;

/// Quanto tempo o aviso fica depois da última mudança.
pub const OSD_TIME: Duration = Duration::from_secs(2);

pub struct Osd {
    pub kind: OsdKind,
    pub percent: u8,
    /// Quando some.
    pub until: Instant,
    /// O canto do aviso (coordenadas da área de trabalho inteira).
    pub loc: Point<i32, Logical>,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

/// O aviso já passou do tempo?
pub fn osd_expired(until: Instant, now: Instant) -> bool {
    now >= until
}

impl Clover {
    /// Mostra (ou atualiza) o aviso e recomeça os 2 s.
    pub fn show_osd(&mut self, kind: OsdKind, percent: u8) {
        let area = self.work_area_at(self.pointer_location);
        let (x, y) = osd_position(area.loc.x, area.loc.y);
        let until = Instant::now() + OSD_TIME;
        match self.osd.as_mut() {
            Some(osd) => {
                osd.kind = kind;
                osd.percent = percent;
                osd.until = until;
                osd.loc = (x, y).into();
            }
            None => {
                self.osd = Some(Osd {
                    kind,
                    percent,
                    until,
                    loc: (x, y).into(),
                    drawn: None,
                });
            }
        }
        self.start_osd_timer();
        self.dirty = true;
    }

    /// Liga o relógio que apaga o aviso (um só, mesmo com muitas teclas seguidas).
    fn start_osd_timer(&mut self) {
        if self.osd_timer_running {
            return;
        }
        self.osd_timer_running = true;
        let inserted = self
            .loop_handle
            .insert_source(Timer::from_duration(OSD_TIME), |_, _, data| {
                let state = &mut data.state;
                let Some(until) = state.osd.as_ref().map(|osd| osd.until) else {
                    state.osd_timer_running = false;
                    return TimeoutAction::Drop;
                };
                if osd_expired(until, Instant::now()) {
                    state.osd = None;
                    state.osd_timer_running = false;
                    state.dirty = true;
                    return TimeoutAction::Drop;
                }
                // Uma tecla nova empurrou o fim: espera até lá.
                TimeoutAction::ToInstant(until)
            });
        if let Err(e) = inserted {
            tracing::warn!("osd timer: {e}");
            self.osd_timer_running = false;
        }
    }

    /// Os elementos do aviso (por cima de tudo).
    pub fn osd_elements(&mut self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<CloverElement>) {
        let Clover {
            osd,
            text,
            config,
            theme_generation,
            ..
        } = self;
        let Some(osd) = osd.as_mut() else {
            return;
        };
        let key = format!("{scale}|{:?}|{}|{theme_generation}", osd.kind, osd.percent);
        let fresh = matches!(&osd.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let list = render(text, &config.theme, scale, osd.kind, osd.percent);
            osd.drawn = Some((key, list));
        }
        let Some((_, list)) = &osd.drawn else {
            return;
        };
        let loc = osd.loc;
        let list = list.clone();
        self.piece_elements(renderer, "osd", &list, loc, scale, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expires_after_the_time() {
        let start = Instant::now();
        let until = start + OSD_TIME;
        assert!(!osd_expired(until, start));
        assert!(!osd_expired(until, start + Duration::from_millis(1999)));
        assert!(osd_expired(until, start + OSD_TIME));
    }
}
