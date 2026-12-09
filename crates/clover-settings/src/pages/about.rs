//! Sobre: versão e arquivos.

use clover_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn page_about(&mut self, ui: &mut Ui) {
        ui.subheading("Version");
        ui.label(&format!("clover {}", env!("CARGO_PKG_VERSION")));
        ui.subheading("Configuration files");
        ui.label_dim(&format!("Your file (wins): {}", self.store.config_path.display()));
        ui.label_dim(&format!(
            "Saved by Settings: {}",
            self.store.settings_path.display()
        ));
    }
}
