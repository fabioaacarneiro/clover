//! Mouse e touchpad.

use clover_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn page_mouse(&mut self, ui: &mut Ui) {
        let m = self.store.config.input.mouse.clone();
        let t = self.store.config.input.touchpad.clone();
        ui.subheading("Mouse");
        self.slider(ui, "Cursor speed", "input.mouse.speed", m.speed, (-1.0, 1.0));
        self.toggle(
            ui,
            "Natural scrolling",
            "input.mouse.natural_scroll",
            m.natural_scroll,
        );
        self.toggle(
            ui,
            "Left-handed buttons",
            "input.mouse.left_handed",
            m.left_handed,
        );
        ui.subheading("Touchpad");
        self.slider(ui, "Touchpad speed", "input.touchpad.speed", t.speed, (-1.0, 1.0));
        self.toggle(ui, "Tap to click", "input.touchpad.tap_to_click", t.tap_to_click);
        self.toggle(
            ui,
            "Natural scrolling (touchpad)",
            "input.touchpad.natural_scroll",
            t.natural_scroll,
        );
        self.toggle(
            ui,
            "Disable while typing",
            "input.touchpad.disable_while_typing",
            t.disable_while_typing,
        );
    }
}
