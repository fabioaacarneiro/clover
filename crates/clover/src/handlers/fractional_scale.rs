//! Escala fracionária (`wp_fractional_scale_v1`): o clover diz a cada app a escala do
//! monitor onde a janela está (125% = 150/120), e o app desenha no tamanho exato dos
//! pixels da tela, sem imagem borrada. Apps sem o protocolo continuam recebendo a
//! escala inteira (2 em 125%) e o clover reduz a imagem, como antes.
//!
//! O Smithay cuida do protocolo; o clover só escolhe a escala de cada superfície:
//! - ao abrir: a do monitor do mouse (onde a janela nova aparece);
//! - a cada quadro: a do monitor que mostra a maior parte da janela
//!   (`outputs::main_output`; ver `render::send_frames`).

use smithay::{
    delegate_fractional_scale,
    desktop::{LayerSurface, Window},
    output::Output,
    reexports::wayland_server::protocol::wl_surface::WlSurface,
    wayland::{
        compositor::with_states,
        fractional_scale::{FractionalScaleHandler, with_fractional_scale},
    },
};

use crate::state::Clover;

impl FractionalScaleHandler for Clover {
    fn new_fractional_scale(&mut self, surface: WlSurface) {
        let output = self
            .space
            .output_under(self.pointer_location)
            .next()
            .or_else(|| self.space.outputs().next())
            .cloned();
        if let Some(output) = output {
            let scale = output.current_scale().fractional_scale();
            with_states(&surface, |states| {
                with_fractional_scale(states, |fractional| fractional.set_preferred_scale(scale));
            });
        }
    }
}

delegate_fractional_scale!(Clover);

impl Clover {
    /// Manda a escala de `output` às janelas que ele mostra mais que os outros
    /// monitores. O Smithay só avisa o app quando o valor muda.
    pub fn send_preferred_scales(&self, output: &Output) {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        let rects: Vec<_> = outputs
            .iter()
            .map(|o| self.space.output_geometry(o).unwrap_or_default())
            .collect();
        let scale = output.current_scale().fractional_scale();
        for window in self.space.elements() {
            let Some(rect) = self.space.element_bbox(window) else {
                continue;
            };
            let main = crate::outputs::main_output(rect, &rects).map(|index| &outputs[index]);
            if main == Some(output) {
                set_window_scale(window, scale);
            }
        }
        // As camadas (painéis de terceiros, a área de trabalho) ficam num monitor só.
        let map = smithay::desktop::layer_map_for_output(output);
        for layer in map.layers() {
            set_layer_scale(layer, scale);
        }
    }
}

fn set_window_scale(window: &Window, scale: f64) {
    window.with_surfaces(|_, states| {
        with_fractional_scale(states, |fractional| fractional.set_preferred_scale(scale));
    });
}

fn set_layer_scale(layer: &LayerSurface, scale: f64) {
    layer.with_surfaces(|_, states| {
        with_fractional_scale(states, |fractional| fractional.set_preferred_scale(scale));
    });
}
