//! wlr-layer-shell: programas de terceiros presos às bordas do monitor, fora das
//! janelas comuns — avisos (mako, dunst), lançadores (wofi, fuzzel), barras (waybar),
//! papéis de parede (swaybg), teclados na tela.
//!
//! Cada superfície fica numa de quatro camadas. Da frente para o fundo, junto com o
//! que o clover desenha:
//!
//! ```text
//!   menus do clover (Iniciar, calendário...) → Overlay → painel → Top → janelas
//!   → Bottom → Background → papel de parede do clover
//! ```
//!
//! O Smithay guarda as superfícies de cada monitor num `LayerMap`
//! (`layer_map_for_output`), que calcula onde cada uma fica (`arrange`) e quanto da
//! borda elas reservam (a "zona exclusiva": as janelas maximizadas e lado a lado não
//! ficam embaixo de uma barra).
//!
//! Teclado: uma superfície que pede o teclado só para ela (`Exclusive`, como um
//! lançador) recebe o foco ao aparecer; as outras (`OnDemand`) quando clicadas.

use smithay::{
    backend::renderer::{
        element::{AsRenderElements, surface::WaylandSurfaceRenderElement},
        gles::GlesRenderer,
    },
    delegate_layer_shell,
    desktop::{LayerSurface, WindowSurfaceType, layer_map_for_output},
    output::Output,
    reexports::wayland_server::protocol::{wl_output::WlOutput, wl_surface::WlSurface},
    utils::{Logical, Point, Rectangle, SERIAL_COUNTER, Scale},
    wayland::{
        compositor::with_states,
        shell::wlr_layer::{
            KeyboardInteractivity, Layer, LayerSurface as WlrLayerSurface, LayerSurfaceData,
            WlrLayerShellHandler, WlrLayerShellState,
        },
    },
};

use crate::render::CloverElement;
use crate::state::Clover;

/// As camadas na frente das janelas (e quais ficam na frente do painel).
pub const OVER_PANEL: [Layer; 1] = [Layer::Overlay];
pub const UNDER_PANEL: [Layer; 1] = [Layer::Top];
/// As camadas atrás das janelas.
pub const BEHIND_WINDOWS: [Layer; 2] = [Layer::Bottom, Layer::Background];

impl WlrLayerShellHandler for Clover {
    fn shell_state(&mut self) -> &mut WlrLayerShellState {
        &mut self.layer_shell_state
    }

    /// Um programa criou uma superfície: vai para o monitor pedido (ou o primeiro).
    fn new_layer_surface(
        &mut self,
        surface: WlrLayerSurface,
        wl_output: Option<WlOutput>,
        _layer: Layer,
        namespace: String,
    ) {
        let asked = wl_output.as_ref().and_then(Output::from_resource);
        let Some(output) = asked.or_else(|| self.space.outputs().next().cloned()) else {
            surface.send_close();
            return;
        };
        tracing::info!("layer-shell: new surface \"{namespace}\" on {}", output.name());
        let mut map = layer_map_for_output(&output);
        if let Err(e) = map.map_layer(&LayerSurface::new(surface, namespace)) {
            tracing::warn!("layer-shell: {e}");
        }
    }

    /// A superfície foi destruída: sai do monitor; o teclado volta para uma janela.
    fn layer_destroyed(&mut self, surface: WlrLayerSurface) {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        for output in outputs {
            let mut map = layer_map_for_output(&output);
            let found = map.layers().find(|l| l.layer_surface() == &surface).cloned();
            if let Some(layer) = found {
                map.unmap_layer(&layer);
            }
        }
        let had_focus = self.keyboard_focus().as_ref() == Some(surface.wl_surface());
        if had_focus {
            let top = self.space.elements().last().cloned();
            self.focus_window(top.as_ref());
        }
        self.after_zones_changed();
        self.dirty = true;
    }
}

delegate_layer_shell!(Clover);

impl Clover {
    /// Chamado a cada `commit`: se a superfície é de camada, recalcula o lugar de todas
    /// do monitor, manda o primeiro "configure" e dá o teclado a quem pede só para si.
    pub fn layer_commit(&mut self, surface: &WlSurface) {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        for output in outputs {
            let mut map = layer_map_for_output(&output);
            let Some(layer) = map
                .layer_for_surface(surface, WindowSurfaceType::TOPLEVEL)
                .cloned()
            else {
                continue;
            };
            let zone_before = map.non_exclusive_zone();
            map.arrange();
            let zone_changed = map.non_exclusive_zone() != zone_before;
            if !initial_configure_sent(surface) {
                layer.layer_surface().send_configure();
            }
            drop(map);
            let wants_keyboard =
                layer.cached_state().keyboard_interactivity == KeyboardInteractivity::Exclusive;
            let in_front = matches!(layer.layer(), Layer::Top | Layer::Overlay);
            if wants_keyboard && in_front && self.keyboard_focus().as_ref() != Some(surface) {
                self.focus_layer(&layer);
            }
            if zone_changed {
                self.after_zones_changed();
            }
            return;
        }
    }

    /// Uma barra chegou, saiu ou mudou a zona reservada: as janelas lado a lado se
    /// arrumam de novo na área que sobrou.
    fn after_zones_changed(&mut self) {
        self.arrange();
    }

    /// A superfície em foco no teclado (janela ou camada).
    fn keyboard_focus(&self) -> Option<WlSurface> {
        self.seat.get_keyboard()?.current_focus()
    }

    /// O teclado está com uma superfície de camada que o pediu só para si (um
    /// lançador como o wofi): o foco que segue o mouse não pode tirá-lo dela.
    pub fn exclusive_layer_has_keyboard(&self) -> bool {
        let Some(focus) = self.keyboard_focus() else {
            return false;
        };
        for output in self.space.outputs() {
            let map = layer_map_for_output(output);
            if let Some(layer) = map.layer_for_surface(&focus, WindowSurfaceType::TOPLEVEL) {
                return layer.cached_state().keyboard_interactivity == KeyboardInteractivity::Exclusive;
            }
        }
        false
    }

    /// Dá o teclado a uma superfície de camada (as janelas ficam "não ativas").
    pub fn focus_layer(&mut self, layer: &LayerSurface) {
        for window in self.space.elements() {
            window.set_activated(false);
        }
        let serial = SERIAL_COUNTER.next_serial();
        if let Some(keyboard) = self.seat.get_keyboard() {
            keyboard.set_focus(self, Some(layer.wl_surface().clone()), serial);
        }
        self.dirty = true;
    }

    /// A área de `area` (coordenadas da tela) que as zonas reservadas pelas barras do
    /// monitor deixam livre.
    pub fn without_layer_zones(
        &self,
        output: &Output,
        area: Rectangle<i32, Logical>,
    ) -> Rectangle<i32, Logical> {
        let Some(output_geo) = self.space.output_geometry(output) else {
            return area;
        };
        let map = layer_map_for_output(output);
        if map.len() == 0 {
            return area;
        }
        let mut free = map.non_exclusive_zone();
        free.loc += output_geo.loc;
        area.intersection(free).unwrap_or(area)
    }

    /// A superfície de camada (de uma das `layers`) sob o ponto `p` da tela, e onde ela
    /// começa na tela.
    pub fn layer_at(
        &self,
        p: Point<f64, Logical>,
        layers: &[Layer],
    ) -> Option<(LayerSurface, Point<i32, Logical>)> {
        let output = self.space.output_under(p).next()?;
        let output_loc = self.space.output_geometry(output)?.loc;
        let map = layer_map_for_output(output);
        let local = p - output_loc.to_f64();
        for &layer in layers {
            if let Some(surface) = map.layer_under(layer, local) {
                let geo = map.layer_geometry(surface)?;
                return Some((surface.clone(), geo.loc + output_loc));
            }
        }
        None
    }

    /// A superfície (ou popup) de camada sob o mouse, para entregar o mouse ao app.
    pub fn layer_surface_under(
        &self,
        p: Point<f64, Logical>,
        layers: &[Layer],
    ) -> Option<(WlSurface, Point<f64, Logical>)> {
        let (layer, origin) = self.layer_at(p, layers)?;
        let (surface, offset) = layer.surface_under(p - origin.to_f64(), WindowSurfaceType::ALL)?;
        Some((surface, (offset + origin).to_f64()))
    }

    /// Clique numa superfície de camada (das `layers`): ela recebe o teclado se aceitar.
    /// Devolve se havia uma superfície ali.
    pub fn layer_press(&mut self, p: Point<f64, Logical>, layers: &[Layer]) -> bool {
        let Some((layer, _)) = self.layer_at(p, layers) else {
            return false;
        };
        if layer.can_receive_keyboard_focus() {
            self.focus_layer(&layer);
        }
        true
    }

    /// Os elementos de desenho das superfícies das `layers` em todos os monitores,
    /// da frente para o fundo.
    pub fn layer_elements(
        &self,
        renderer: &mut GlesRenderer,
        scale: f64,
        layers: &[Layer],
        out: &mut Vec<CloverElement>,
    ) {
        for output in self.space.outputs() {
            let Some(output_geo) = self.space.output_geometry(output) else {
                continue;
            };
            let map = layer_map_for_output(output);
            for &layer in layers {
                // A última mapeada fica na frente.
                for surface in map.layers_on(layer).rev() {
                    let Some(geo) = map.layer_geometry(surface) else {
                        continue;
                    };
                    let loc = (geo.loc + output_geo.loc).to_physical_precise_round(scale);
                    let elements: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                        surface.render_elements(renderer, loc, Scale::from(scale), 1.0);
                    out.extend(elements.into_iter().map(CloverElement::from));
                }
            }
        }
    }

    /// Avisa as superfícies de camada de um monitor que o quadro saiu.
    pub fn send_layer_frames(&self, output: &Output) {
        let elapsed = self.start_time.elapsed();
        let map = layer_map_for_output(output);
        for layer in map.layers() {
            layer.send_frame(output, elapsed, Some(std::time::Duration::ZERO), |_, _| {
                Some(output.clone())
            });
        }
    }
}

/// O primeiro "configure" já foi mandado para a superfície.
fn initial_configure_sent(surface: &WlSurface) -> bool {
    with_states(surface, |states| {
        states
            .data_map
            .get::<LayerSurfaceData>()
            .and_then(|data| data.lock().ok().map(|d| d.initial_configure_sent))
            .unwrap_or(true)
    })
}
