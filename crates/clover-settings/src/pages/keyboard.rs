//! Teclado: layout e repetição.

use clover_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn page_keyboard(&mut self, ui: &mut Ui) {
        let k = self.store.config.input.keyboard.clone();
        ui.subheading("Layout");
        ui.label("Keyboard layout (xkb name: us, br, de...)");
        ui.row(|ui| {
            ui.text_input("layout", &mut self.keyboard_layout, "us");
            if ui.button("Save").clicked {
                let layout = self.keyboard_layout.clone();
                self.store.set_text("input.keyboard.layout", &layout);
            }
        });
        ui.subheading("Repeat");
        self.int_slider(
            ui,
            "Repeat delay (ms)",
            "input.keyboard.repeat_delay",
            k.repeat_delay as f64,
            (150.0, 1000.0),
        );
        self.int_slider(
            ui,
            "Repeat rate (per second)",
            "input.keyboard.repeat_rate",
            k.repeat_rate as f64,
            (5.0, 60.0),
        );
    }
}
