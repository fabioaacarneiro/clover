//! Os protocolos de inatividade dos apps:
//! - `zwp_idle_inhibit_manager_v1` (idle-inhibit): um app (player de vídeo, chamada)
//!   pede a tela acesa enquanto uma superfície dele está visível. O Smithay faz o
//!   protocolo; o clover só guarda a lista de superfícies (`idle_inhibitors`).
//! - `ext_idle_notifier_v1` (ext-idle-notify): programas como o `swayidle` pedem um
//!   aviso depois de N ms sem uso ("idled") e outro no próximo uso ("resumed").
//!
//! Por que o ext-idle-notify é escrito aqui à mão: o `IdleNotifierState` do Smithay
//! liga timers num laço de eventos cujo dado é o próprio estado do Wayland (`Clover`);
//! o laço do clover carrega o `CalloopData`, então ele não serve. São poucas linhas:
//! cada aviso guarda o prazo, e o relógio de `idle.rs` confere.

use std::time::{Duration, Instant};

use smithay::{
    delegate_idle_inhibit,
    desktop::{WindowSurfaceType, layer_map_for_output},
    reexports::{
        wayland_protocols::ext::idle_notify::v1::server::{
            ext_idle_notification_v1::{self, ExtIdleNotificationV1},
            ext_idle_notifier_v1::{self, ExtIdleNotifierV1},
        },
        wayland_server::{
            Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
            protocol::wl_surface::WlSurface,
        },
    },
    wayland::{compositor::get_parent, idle_inhibit::IdleInhibitHandler},
};

use crate::state::Clover;

/// Um aviso de inatividade pedido por um app.
pub struct IdleNotification {
    resource: ExtIdleNotificationV1,
    timeout: Duration,
    /// `get_idle_notification` (versão 1) respeita os apps que pedem a tela acesa;
    /// `get_input_idle_notification` (versão 2) olha só o teclado e o mouse.
    respects_inhibitors: bool,
    /// Já mandou "idled" (espera o próximo uso para mandar "resumed").
    idled: bool,
}

impl IdleInhibitHandler for Clover {
    fn inhibit(&mut self, surface: WlSurface) {
        if !self.idle_inhibitors.contains(&surface) {
            self.idle_inhibitors.push(surface);
        }
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        self.idle_inhibitors.retain(|s| *s != surface);
    }
}

delegate_idle_inhibit!(Clover);

impl Clover {
    /// A superfície está na tela agora? (Janela na área de trabalho atual e não
    /// minimizada, ou camada do layer-shell.) As superfícies mortas contam como não.
    pub fn surface_is_visible(&self, surface: &WlSurface) -> bool {
        if !surface.is_alive() {
            return false;
        }
        let mut root = surface.clone();
        while let Some(parent) = get_parent(&root) {
            root = parent;
        }
        // `window_for_surface` só procura no `space`: janelas na tela (as minimizadas e
        // as de outras áreas de trabalho ficam fora dele).
        if self.window_for_surface(&root).is_some() {
            return true;
        }
        self.space.outputs().any(|output| {
            layer_map_for_output(output)
                .layer_for_surface(&root, WindowSurfaceType::TOPLEVEL)
                .is_some()
        })
    }

    /// Manda "resumed" a quem já recebeu "idled" (o usuário voltou).
    pub fn idle_notify_resumed(&mut self) {
        for notification in &mut self.idle_notifications {
            if notification.idled {
                notification.idled = false;
                notification.resource.resumed();
            }
        }
    }

    /// Manda "idled" a quem venceu e devolve os próximos prazos (para o relógio
    /// acordar a tempo). `offset`: o tempo parado fingido pelo comando `idle-for`.
    pub fn idle_notify_tick(&mut self, now: Instant, offset: Duration) -> Vec<Instant> {
        self.idle_notifications.retain(|n| n.resource.is_alive());
        let mut deadlines = Vec::new();
        for notification in &mut self.idle_notifications {
            if notification.idled {
                continue;
            }
            if notification.respects_inhibitors && self.idle.inhibited {
                continue;
            }
            let since = if notification.respects_inhibitors {
                self.idle.idle_since
            } else {
                self.idle.last_input
            };
            let idle_for = now.duration_since(since) + offset;
            if idle_for >= notification.timeout {
                notification.idled = true;
                notification.resource.idled();
            } else {
                deadlines.push(now + (notification.timeout - idle_for));
            }
        }
        deadlines
    }
}

impl GlobalDispatch<ExtIdleNotifierV1, ()> for Clover {
    fn bind(
        _state: &mut Self,
        _handle: &DisplayHandle,
        _client: &Client,
        resource: New<ExtIdleNotifierV1>,
        _global_data: &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(resource, ());
    }
}

impl Dispatch<ExtIdleNotifierV1, ()> for Clover {
    fn request(
        state: &mut Self,
        _client: &Client,
        _resource: &ExtIdleNotifierV1,
        request: ext_idle_notifier_v1::Request,
        _data: &(),
        _handle: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        // O clover tem um teclado e um mouse só (um "seat"): o seat pedido é ignorado.
        let (id, timeout, respects_inhibitors) = match request {
            ext_idle_notifier_v1::Request::GetIdleNotification { id, timeout, .. } => (id, timeout, true),
            ext_idle_notifier_v1::Request::GetInputIdleNotification { id, timeout, .. } => {
                (id, timeout, false)
            }
            _ => return,
        };
        let resource = data_init.init(id, ());
        state.idle_notifications.push(IdleNotification {
            resource,
            timeout: Duration::from_millis(timeout as u64),
            respects_inhibitors,
            idled: false,
        });
    }
}

impl Dispatch<ExtIdleNotificationV1, ()> for Clover {
    fn request(
        state: &mut Self,
        _client: &Client,
        resource: &ExtIdleNotificationV1,
        request: ext_idle_notification_v1::Request,
        _data: &(),
        _handle: &DisplayHandle,
        _data_init: &mut DataInit<'_, Self>,
    ) {
        if let ext_idle_notification_v1::Request::Destroy = request {
            state.idle_notifications.retain(|n| n.resource != *resource);
        }
    }
}
