//! Os protocolos de inatividade, para os testes do clover:
//! - `--inhibit-idle`: pede a tela acesa enquanto a janela estiver visível;
//! - `--idle-notify MS`: pede o aviso de inatividade de MS milissegundos e escreve
//!   `idled` e `resumed` na saída padrão, uma linha por aviso (o cenário redireciona
//!   para um arquivo e confere).

use std::io::Write;

use wayland_client::{
    Connection, Dispatch, QueueHandle,
    globals::GlobalList,
    protocol::{wl_seat::WlSeat, wl_surface::WlSurface},
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1::{self, ExtIdleNotificationV1},
    ext_idle_notifier_v1::ExtIdleNotifierV1,
};
use wayland_protocols::wp::idle_inhibit::zv1::client::{
    zwp_idle_inhibit_manager_v1::ZwpIdleInhibitManagerV1, zwp_idle_inhibitor_v1::ZwpIdleInhibitorV1,
};

use crate::App;

/// Pede a tela acesa para `surface`. Devolve o inibidor (destruído quando o app sai).
pub fn inhibit(globals: &GlobalList, qh: &QueueHandle<App>, surface: &WlSurface) -> ZwpIdleInhibitorV1 {
    let manager: ZwpIdleInhibitManagerV1 = globals.bind(qh, 1..=1, ()).expect("zwp_idle_inhibit_manager_v1");
    manager.create_inhibitor(surface, qh, ())
}

/// Pede o aviso de inatividade de `timeout_ms`.
pub fn notify(globals: &GlobalList, qh: &QueueHandle<App>, timeout_ms: u32) -> ExtIdleNotificationV1 {
    let notifier: ExtIdleNotifierV1 = globals.bind(qh, 1..=1, ()).expect("ext_idle_notifier_v1");
    let seat: WlSeat = globals.bind(qh, 1..=1, ()).expect("wl_seat");
    notifier.get_idle_notification(timeout_ms, &seat, qh, ())
}

impl Dispatch<ExtIdleNotificationV1, ()> for App {
    fn event(
        _: &mut Self,
        _: &ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let line = match event {
            ext_idle_notification_v1::Event::Idled => "idled",
            ext_idle_notification_v1::Event::Resumed => "resumed",
            _ => return,
        };
        println!("{line}");
        let _ = std::io::stdout().flush();
    }
}

// Os objetos abaixo não mandam eventos que o teste use.
wayland_client::delegate_noop!(App: ignore ZwpIdleInhibitManagerV1);
wayland_client::delegate_noop!(App: ignore ZwpIdleInhibitorV1);
wayland_client::delegate_noop!(App: ignore ExtIdleNotifierV1);
wayland_client::delegate_noop!(App: ignore WlSeat);
