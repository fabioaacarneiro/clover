//! Atalhos (só para ver; editar é no config.lua).

use olwm_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn page_shortcuts(&mut self, ui: &mut Ui) {
        ui.label_dim("Edit shortcuts in config.lua (keys = { ... }); editing here comes later.");
        // A página inteira já rola: a lista vai direto nela.
        let keys = self.store.config.keys.clone();
        let sets = [
            ("Both modes", &keys.global),
            ("Floating (Windows 10)", &keys.float),
            ("Tiling (i3)", &keys.tiling),
        ];
        for (title, set) in sets {
            ui.subheading(title);
            for (combo, action) in set {
                ui.row(|ui| {
                    let r = ui.allocate(220.0, 24.0);
                    let color = ui.theme().colors.window_text;
                    ui.draw_text_in(combo, r, r.x, 14.0, color);
                    ui.label_dim(action);
                });
            }
        }
    }
}
