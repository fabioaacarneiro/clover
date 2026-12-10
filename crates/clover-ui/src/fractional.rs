//! Escala fracionária (125%, 150%...) pelos protocolos `wp_fractional_scale_v1` e
//! `wp_viewporter`: o clover diz a escala certa do monitor ("preferida", em 1/120) e a
//! janela desenha no tamanho exato dos pixels da tela, sem o clover reduzir a imagem
//! (o que deixaria o texto borrado).
//!
//! Como funciona:
//! - a imagem tem `round(largura * escala) × round(altura * escala)` pixels;
//! - `set_buffer_scale(1)` (a imagem não diz a escala dela);
//! - o `viewport` diz ao clover o tamanho lógico (`set_destination`), e ele encaixa a
//!   imagem nesse tamanho, pixel por pixel.
//!
//! Sem os protocolos (outro compositor), a janela continua na escala inteira.

use smithay_client_toolkit::dispatch2::Dispatch2;
use smithay_client_toolkit::reexports::protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use smithay_client_toolkit::reexports::protocols::wp::viewporter::client::{
    wp_viewport::WpViewport, wp_viewporter::WpViewporter,
};
use wayland_client::{Connection, Proxy, QueueHandle, globals::GlobalList, protocol::wl_surface::WlSurface};

use crate::window::Runner;

/// A escala fracionária de uma superfície.
pub(crate) struct Fractional {
    /// Guardado para o objeto durar tanto quanto a janela.
    _scale: WpFractionalScaleV1,
    viewport: WpViewport,
}

impl Fractional {
    /// Liga os dois protocolos para `surface`. `None` se o servidor não tem algum deles.
    pub(crate) fn new(
        globals: &GlobalList,
        qh: &QueueHandle<Runner>,
        surface: &WlSurface,
    ) -> Option<Fractional> {
        let manager: WpFractionalScaleManagerV1 = globals.bind(qh, 1..=1, FractionalData).ok()?;
        let viewporter: WpViewporter = globals.bind(qh, 1..=1, FractionalData).ok()?;
        Some(Fractional {
            _scale: manager.get_fractional_scale(surface, qh, FractionalData),
            viewport: viewporter.get_viewport(surface, qh, FractionalData),
        })
    }

    /// Diz ao clover o tamanho lógico da janela (a imagem tem o tamanho físico).
    pub(crate) fn set_logical_size(&self, width: i32, height: i32) {
        self.viewport.set_destination(width, height);
    }
}

/// O tamanho da imagem em pixels da tela: o lógico vezes a escala, arredondado.
pub fn physical_size(width: u32, height: u32, scale: f64) -> (i32, i32) {
    let w = (width as f64 * scale).round() as i32;
    let h = (height as f64 * scale).round() as i32;
    (w.max(1), h.max(1))
}

/// Os dados dos objetos destes protocolos. O SCTK entrega os eventos de cada objeto
/// ao `Dispatch2` dos dados dele (por isso um tipo próprio, e não `()`).
pub(crate) struct FractionalData;

/// A escala preferida chegou (em 1/120: 150 = 125%).
impl Dispatch2<WpFractionalScaleV1, Runner> for FractionalData {
    fn event(
        &self,
        runner: &mut Runner,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        _: &Connection,
        _: &QueueHandle<Runner>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            runner.set_fractional_scale(scale as f64 / 120.0);
        }
    }
}

// Estes objetos não mandam eventos.
impl Dispatch2<WpFractionalScaleManagerV1, Runner> for FractionalData {
    fn event(
        &self,
        _: &mut Runner,
        _: &WpFractionalScaleManagerV1,
        _: <WpFractionalScaleManagerV1 as Proxy>::Event,
        _: &Connection,
        _: &QueueHandle<Runner>,
    ) {
    }
}
impl Dispatch2<WpViewporter, Runner> for FractionalData {
    fn event(
        &self,
        _: &mut Runner,
        _: &WpViewporter,
        _: <WpViewporter as Proxy>::Event,
        _: &Connection,
        _: &QueueHandle<Runner>,
    ) {
    }
}
impl Dispatch2<WpViewport, Runner> for FractionalData {
    fn event(
        &self,
        _: &mut Runner,
        _: &WpViewport,
        _: <WpViewport as Proxy>::Event,
        _: &Connection,
        _: &QueueHandle<Runner>,
    ) {
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tamanho_fisico_em_125() {
        assert_eq!(physical_size(800, 600, 1.25), (1000, 750));
        assert_eq!(physical_size(801, 1, 1.25), (1001, 1));
        assert_eq!(physical_size(800, 600, 1.0), (800, 600));
    }
}
