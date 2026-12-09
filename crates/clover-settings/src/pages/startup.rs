//! Programas que abrem com a sessão.

use clover_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn page_startup(&mut self, ui: &mut Ui) {
        ui.subheading("Startup apps");
        ui.label("Commands started when you sign in.");
        let mut list = self.store.config.autostart.clone();
        let mut remove = None;
        for (i, command) in list.iter().enumerate() {
            ui.row(|ui| {
                if ui.button("Remove").clicked {
                    remove = Some(i);
                }
                ui.label(command);
            });
        }
        ui.row(|ui| {
            ui.text_input("new", &mut self.new_autostart, "Command (for example: nm-applet)");
            if ui.accent_button("Add").clicked && !self.new_autostart.trim().is_empty() {
                list.push(self.new_autostart.trim().to_string());
                self.new_autostart.clear();
                remove = Some(usize::MAX);
            }
        });
        if let Some(i) = remove {
            if i < list.len() {
                list.remove(i);
            }
            self.store.set_list("autostart", list);
        }
    }
}
