//! Respostas aos protocolos Wayland.

mod dmabuf;
pub mod fractional_scale;
pub mod idle;
pub mod layer_shell;
pub mod screencopy;
pub mod xdg_activation;
mod xdg_shell;

use smithay::{
    backend::renderer::utils::on_commit_buffer_handler,
    delegate_compositor, delegate_data_device, delegate_output, delegate_primary_selection, delegate_seat,
    delegate_shm, delegate_viewporter, delegate_xdg_decoration,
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
            primary_selection::{PrimarySelectionHandler, PrimarySelectionState, set_primary_focus},
        },
        shell::xdg::{ToplevelSurface, decoration::XdgDecorationHandler},
        shm::{ShmHandler, ShmState},
    },
};

use crate::state::{ClientState, Clover};

impl CompositorHandler for Clover {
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

impl BufferHandler for Clover {
    fn buffer_destroyed(&mut self, _buffer: &wl_buffer::WlBuffer) {}
}

impl ShmHandler for Clover {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl SeatHandler for Clover {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Clover> {
        &mut self.seat_state
    }

    fn cursor_image(&mut self, _seat: &Seat<Self>, image: CursorImageStatus) {
        // Na sessão de verdade o clover desenha a seta (ver `cursor.rs`); na janela
        // (winit) quem desenha é o desktop por baixo.
        self.cursor_status = image;
        self.dirty = true;
    }

    fn focus_changed(&mut self, seat: &Seat<Self>, focused: Option<&WlSurface>) {
        let dh = &self.display_handle;
        let client = focused.and_then(|s| dh.get_client(s.id()).ok());
        set_data_device_focus(dh, seat, client.clone());
        // A seleção do botão do meio também acompanha o foco do teclado.
        set_primary_focus(dh, seat, client);
        // Ganhou o foco: o botão do painel deixa de pedir atenção.
        self.clear_attention(focused);
        self.dirty = true;
    }
}

/// A área de transferência. Quase sempre o dono é um app (o Smithay faz tudo); quando
/// o clover copia um print, ele mesmo é o dono, com os bytes do PNG.
impl SelectionHandler for Clover {
    type SelectionUserData = Option<std::sync::Arc<Vec<u8>>>;

    fn send_selection(
        &mut self,
        _ty: smithay::wayland::selection::SelectionTarget,
        mime_type: String,
        fd: std::os::fd::OwnedFd,
        _seat: Seat<Self>,
        user_data: &Self::SelectionUserData,
    ) {
        if mime_type != "image/png" {
            return;
        }
        if let Some(png) = user_data {
            crate::screenshot::send_png(fd, png.clone());
        }
    }
}

impl DataDeviceHandler for Clover {
    fn data_device_state(&self) -> &DataDeviceState {
        &self.data_device_state
    }
}
impl ClientDndGrabHandler for Clover {}

/// A seleção do botão do meio (o texto selecionado num app, colado com o clique do
/// meio em outro). O Smithay faz o protocolo; o clover só guarda o estado.
impl PrimarySelectionHandler for Clover {
    fn primary_selection_state(&self) -> &PrimarySelectionState {
        &self.primary_selection_state
    }
}
impl ServerDndGrabHandler for Clover {}

impl OutputHandler for Clover {}

/// Barra de título: no modo float o clover desenha a dele (a do Windows 10).
impl XdgDecorationHandler for Clover {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        tracing::debug!("xdg-decoration: server side");
        set_decoration(&toplevel, DecorationMode::ServerSide);
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, _mode: DecorationMode) {
        // O visual é do clover: mesmo pedindo a própria barra, o app recebe a nossa.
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

delegate_compositor!(Clover);
delegate_shm!(Clover);
delegate_seat!(Clover);
delegate_data_device!(Clover);
delegate_primary_selection!(Clover);
delegate_output!(Clover);
delegate_xdg_decoration!(Clover);
delegate_viewporter!(Clover);
