//! Respostas aos protocolos Wayland.

mod dmabuf;
pub mod layer_shell;
mod xdg_shell;

use smithay::{
    backend::renderer::utils::on_commit_buffer_handler,
    delegate_compositor, delegate_data_device, delegate_output, delegate_seat, delegate_shm,
    delegate_viewporter, delegate_xdg_decoration,
    input::{Seat, SeatHandler, SeatState, pointer::CursorImageStatus},
    reexports::{
        wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode,
        wayland_server::{
            Client, Resource,
            protocol::{wl_buffer, wl_surface::WlSurface},
        },
    },
    wayland::{
        buffer::BufferHandler,
        compositor::{
            CompositorClientState, CompositorHandler, CompositorState, get_parent, is_sync_subsurface,
        },
        output::OutputHandler,
        selection::{
            SelectionHandler,
            data_device::{
                ClientDndGrabHandler, DataDeviceHandler, DataDeviceState, ServerDndGrabHandler,
                set_data_device_focus,
            },
        },
        shell::xdg::{ToplevelSurface, decoration::XdgDecorationHandler},
        shm::{ShmHandler, ShmState},
    },
};

use crate::state::{ClientState, Olwm};

impl CompositorHandler for Olwm {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        &client
            .get_data::<ClientState>()
            .expect("cliente sem ClientState")
            .compositor_state
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        if !is_sync_subsurface(surface) {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            let window = self.window_for_surface(&root);
            if let Some(window) = window {
                window.on_commit();
                if self.uses_float_frame(&window) {
                    self.place_new_window(&window);
                }
                crate::grabs::handle_resize_commit(self, &window);
            }
        }
        xdg_shell::handle_commit(&mut self.popups, &self.space, surface);
        self.layer_commit(surface);
        self.dirty = true;
    }
}

impl BufferHandler for Olwm {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl ShmHandler for Olwm {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for Olwm {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Olwm> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        // Na sessão de verdade o olwm desenha a seta (ver `cursor.rs`); na janela
        // (winit) quem desenha é o desktop por baixo.
        self.cursor_status = image;
        self.dirty = true;
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let dh = &self.display_handle;
        let client = focused.and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client);
        self.dirty = true;
    }
}

impl SelectionHandler for Olwm {
    type SelectionUserData = ();
}

impl DataDeviceHandler for Olwm {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}
impl ClientDndGrabHandler for Olwm {}
impl ServerDndGrabHandler for Olwm {}

impl OutputHandler for Olwm {}

/// Barra de título: no modo float o olwm desenha a dele (a do Windows 10).
impl XdgDecorationHandler for Olwm {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        tracing::debug!("xdg-decoration: server side");
        set_decoration(&toplevel, DecorationMode::ServerSide);
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, _mode: DecorationMode) {
        // O visual é do olwm: mesmo pedindo a própria barra, o app recebe a nossa.
        set_decoration(&toplevel, DecorationMode::ServerSide);
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        set_decoration(&toplevel, DecorationMode::ServerSide);
    }
}

fn set_decoration(toplevel: &ToplevelSurface, mode: DecorationMode) {
    toplevel.with_pending_state(|s| s.decoration_mode = Some(mode));
    if toplevel.is_initial_configure_sent() {
        toplevel.send_pending_configure();
    }
}

delegate_compositor!(Olwm);
delegate_shm!(Olwm);
delegate_seat!(Olwm);
delegate_data_device!(Olwm);
delegate_output!(Olwm);
delegate_xdg_decoration!(Olwm);
delegate_viewporter!(Olwm);
