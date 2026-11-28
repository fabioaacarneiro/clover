//! xdg-shell: janelas (toplevels) e menus/popups dos apps.

use smithay::{
    delegate_xdg_shell,
    desktop::{PopupKind, PopupManager, Space, Window, find_popup_root_surface, get_popup_toplevel_coords},
    input::{Seat, pointer::GrabStartData},
    reexports::{
        wayland_protocols::xdg::shell::server::xdg_toplevel,
        wayland_server::{
            Resource,
            protocol::{wl_output::WlOutput, wl_seat, wl_surface::WlSurface},
        },
    },
    utils::{Rectangle, Serial},
    wayland::{
        compositor::with_states,
        shell::xdg::{
            PopupSurface, PositionerState, ToplevelSurface, XdgShellHandler, XdgShellState,
            XdgToplevelSurfaceData,
        },
    },
};

use clover_config::WmMode;

use crate::state::Clover;
use crate::window_data::with_data;

impl XdgShellHandler for Clover {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let window = Window::new_wayland_window(surface);
        let id = self.next_window_id;
        self.next_window_id += 1;
        let workspace = self.active_workspace;
        with_data(&window, |d| {
            d.id = id;
            d.workspace = workspace;
        });
        self.windows.push(window.clone());
        // Posição provisória: a definitiva vem no primeiro quadro (float) ou do
        // arranjo (tiling).
        let area = self.work_area_at(self.pointer_location);
        self.space.map_element(window.clone(), area.loc, false);
        if self.greeter {
            // Tela de login: a janela ocupa a tela toda (sem moldura).
            self.set_fullscreen(&window, true);
            self.focus_window(Some(&window));
            return;
        }
        if self.mode == WmMode::Tiling {
            // Diálogos flutuam (como no i3); as outras janelas entram na árvore.
            if crate::window_data::is_dialog(&window) {
                with_data(&window, |d| d.floating = true);
            } else {
                self.tile_new_window(&window);
            }
        }
        self.focus_window(Some(&window));
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        let closed = self
            .windows
            .iter()
            .find(|w| w.toplevel() == Some(&surface))
            .cloned();
        self.windows.retain(|w| w.toplevel() != Some(&surface));
        self.minimized.retain(|w| w.toplevel() != Some(&surface));
        self.hover = None;
        self.pressed = None;
        self.dirty = true;
        let Some(closed) = closed else { return };
        self.space.unmap_elem(&closed);
        if self.mode == WmMode::Tiling {
            let (id, workspace) = with_data(&closed, |d| (d.id, d.workspace));
            self.tile_window_closed(id, workspace);
            return;
        }
        let had_focus = match self.focused_window() {
            Some(w) => w == closed,
            None => true,
        };
        if had_focus {
            self.focus_topmost();
        }
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        self.unconstrain_popup(&surface);
        if let Err(e) = self.popups.track_popup(PopupKind::Xdg(surface)) {
            tracing::warn!("popup: {e}");
        }
    }

    fn reposition_request(&mut self, surface: PopupSurface, positioner: PositionerState, token: u32) {
        surface.with_pending_state(|state| {
            state.geometry = positioner.get_geometry();
            state.positioner = positioner;
        });
        self.unconstrain_popup(&surface);
        surface.send_repositioned(token);
    }

    fn move_request(&mut self, surface: ToplevelSurface, seat: wl_seat::WlSeat, serial: Serial) {
        let Some(seat) = Seat::<Clover>::from_resource(&seat) else {
            return;
        };
        let Some(start) = check_grab(&seat, surface.wl_surface(), serial) else {
            return;
        };
        if let Some(window) = self.window_for(&surface) {
            self.start_move(window, start, serial);
        }
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        seat: wl_seat::WlSeat,
        serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    ) {
        let Some(seat) = Seat::<Clover>::from_resource(&seat) else {
            return;
        };
        let Some(start) = check_grab(&seat, surface.wl_surface(), serial) else {
            return;
        };
        if let Some(window) = self.window_for(&surface) {
            self.start_resize(window, start, edges.into(), serial);
        }
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(w) = self.window_for(&surface)
            && !crate::window_data::is_maximized(&w)
        {
            self.toggle_maximize(&w);
        }
        if surface.is_initial_configure_sent() {
            surface.send_pending_configure();
        }
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(w) = self.window_for(&surface)
            && crate::window_data::is_maximized(&w)
        {
            self.toggle_maximize(&w);
        }
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        match self.window_for(&surface) {
            Some(w) => self.set_fullscreen(&w, true),
            // Antes de aparecer: só marca (o primeiro tamanho já vem com a tela cheia).
            None => surface.with_pending_state(|s| {
                s.states.set(xdg_toplevel::State::Fullscreen);
            }),
        }
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        if let Some(w) = self.window_for(&surface) {
            self.set_fullscreen(&w, false);
        }
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some(w) = self.window_for(&surface) {
            self.minimize(&w);
        }
    }

    fn title_changed(&mut self, _surface: ToplevelSurface) {
        // No tiling, as barras e abas mostram o título: refaz o arranjo.
        self.arrange();
        self.dirty = true;
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: wl_seat::WlSeat, _serial: Serial) {
        // Menus com "grab" (fechar ao clicar fora) vêm junto com o menu Iniciar.
    }
}

delegate_xdg_shell!(Clover);

/// O pedido de mover/redimensionar veio mesmo de um clique nesse app.
fn check_grab(seat: &Seat<Clover>, surface: &WlSurface, serial: Serial) -> Option<GrabStartData<Clover>> {
    let pointer = seat.get_pointer()?;
    if !pointer.has_grab(serial) {
        return None;
    }
    let start_data = pointer.grab_start_data()?;
    let (focus, _) = start_data.focus.as_ref()?;
    if !focus.id().same_client_as(&surface.id()) {
        return None;
    }
    Some(start_data)
}

/// Primeiro `configure` das janelas e dos popups.
pub fn handle_commit(popups: &mut PopupManager, space: &Space<Window>, surface: &WlSurface) {
    if let Some(window) = space
        .elements()
        .find(|w| w.toplevel().is_some_and(|t| t.wl_surface() == surface))
        .cloned()
    {
        let initial_configure_sent = with_states(surface, |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|d| d.lock().ok().map(|d| d.initial_configure_sent))
                .unwrap_or(true)
        });
        if !initial_configure_sent && let Some(t) = window.toplevel() {
            t.send_configure();
        }
    }

    popups.commit(surface);
    if let Some(PopupKind::Xdg(xdg)) = popups.find_popup(surface)
        && !xdg.is_initial_configure_sent()
    {
        // O primeiro configure sempre é permitido.
        let _ = xdg.send_configure();
    }
}

impl Clover {
    pub fn window_for(&self, surface: &ToplevelSurface) -> Option<Window> {
        self.space
            .elements()
            .find(|w| w.toplevel() == Some(surface))
            .cloned()
    }

    /// Mantém o menu do app dentro do monitor.
    fn unconstrain_popup(&self, popup: &PopupSurface) {
        let Ok(root) = find_popup_root_surface(&PopupKind::Xdg(popup.clone())) else {
            return;
        };
        let Some(window) = self
            .space
            .elements()
            .find(|w| w.toplevel().is_some_and(|t| t.wl_surface() == &root))
        else {
            return;
        };
        let Some(window_geo) = self.space.element_geometry(window) else {
            return;
        };
        let area = self.work_area_at(window_geo.loc.to_f64());
        let mut target: Rectangle<i32, _> = area;
        target.loc -= get_popup_toplevel_coords(&PopupKind::Xdg(popup.clone()));
        target.loc -= window_geo.loc;
        popup.with_pending_state(|state| {
            state.geometry = state.positioner.get_unconstrained_geometry(target);
        });
    }
}
