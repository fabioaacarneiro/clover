//! `--report-scale ARQUIVO`: pede a escala fracionária (`wp_fractional_scale_v1`) e
//! escreve no arquivo cada escala preferida recebida, em 1/120 (`150` = 125%). O
//! cenário confere com `expect-file`.

use std::path::PathBuf;

use wayland_client::{
    Connection, Dispatch, QueueHandle, globals::GlobalList, protocol::wl_surface::WlSurface,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};

use crate::App;

/// Pede a escala de `surface`; os valores vão para `path`.
pub fn report(
    globals: &GlobalList,
    qh: &QueueHandle<App>,
    surface: &WlSurface,
    path: PathBuf,
) -> WpFractionalScaleV1 {
    let manager: WpFractionalScaleManagerV1 = globals
        .bind(qh, 1..=1, ())
        .expect("wp_fractional_scale_manager_v1");
    manager.get_fractional_scale(surface, qh, path)
}

impl Dispatch<WpFractionalScaleV1, PathBuf> for App {
    fn event(
        _: &mut Self,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        path: &PathBuf,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            let _ = std::fs::write(path, format!("{scale}\n"));
        }
    }
}

wayland_client::delegate_noop!(App: ignore WpFractionalScaleManagerV1);
