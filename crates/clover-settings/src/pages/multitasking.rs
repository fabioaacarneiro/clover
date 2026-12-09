//! Multitarefa (antes "Windows"): modo ao iniciar, Aero Snap, foco, tiling.

use clover_config::WmMode;
use clover_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn page_multitasking(&mut self, ui: &mut Ui) {
        ui.subheading("Layout mode at startup");
        let mode = match self.store.config.general.mode {
            WmMode::Float => "float",
            WmMode::Tiling => "tiling",
        };
        let modes = [
            ("float", "Floating windows (Windows 10)"),
            ("tiling", "Tiling (i3)"),
        ];
        self.choice(
            ui,
            "Switch at any time with Mod+Shift+T.",
            "general.mode",
            &modes,
            mode,
        );

        ui.subheading("Floating windows");
        let snap = self.store.config.float.snap;
        self.toggle(ui, "Snap windows to screen edges", "float.snap", snap);
        let ffm = self.store.config.float.focus_follows_mouse;
        self.toggle(ui, "Focus follows the mouse", "float.focus_follows_mouse", ffm);

        ui.subheading("Tiling");
        let titlebars = self.store.config.tiling.titlebars;
        self.toggle(ui, "Title bars on tiled windows", "tiling.titlebars", titlebars);
        let tffm = self.store.config.tiling.focus_follows_mouse;
        self.toggle(
            ui,
            "Focus follows the mouse (tiling)",
            "tiling.focus_follows_mouse",
            tffm,
        );
        let inner = self.store.config.tiling.gaps_inner as f64;
        self.int_slider(
            ui,
            "Gaps between windows",
            "tiling.gaps_inner",
            inner.round(),
            (0.0, 32.0),
        );
        let outer = self.store.config.tiling.gaps_outer as f64;
        self.int_slider(
            ui,
            "Gaps at the screen edges",
            "tiling.gaps_outer",
            outer.round(),
            (0.0, 32.0),
        );
    }
}
