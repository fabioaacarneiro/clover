//! Monitores: resolução, escala e ligar/desligar (vale na sessão de verdade; o
//! compositor conta quais monitores e resoluções existem — `outputs_info`).

use clover_ui::Ui;

use crate::Settings;

/// Escalas oferecidas, como no Windows 10.
const SCALES: [(f64, &str); 5] = [
    (1.0, "100%"),
    (1.25, "125%"),
    (1.5, "150%"),
    (1.75, "175%"),
    (2.0, "200%"),
];

impl Settings {
    pub fn page_display(&mut self, ui: &mut Ui) {
        self.brightness_section(ui);
        if self.outputs.is_empty() {
            ui.label_dim("No display information (is clover running?).");
            return;
        }
        ui.label_dim("Changes apply to the displays when clover runs as your session.");
        let several = self.outputs.len() > 1;
        for output in self.outputs.clone() {
            ui.subheading(&output.name);
            let base = format!("outputs.{}", output.name);
            // Resolução: as maiores primeiro (como o monitor manda), no máximo 8.
            let modes: Vec<(&str, &str)> = output
                .modes
                .iter()
                .take(8)
                .map(|m| (m.as_str(), m.as_str()))
                .collect();
            let current_mode = self
                .store
                .config
                .outputs
                .get(&output.name)
                .map(|o| o.mode.clone())
                .filter(|m| !m.is_empty());
            let current_mode = current_mode.unwrap_or(output.mode.clone());
            self.choice(ui, "Resolution", &format!("{base}.mode"), &modes, &current_mode);

            ui.label("Scale");
            let labels: Vec<&str> = SCALES.iter().map(|(_, l)| *l).collect();
            let mut index = SCALES
                .iter()
                .position(|(s, _)| (*s - output.scale).abs() < 0.01)
                .unwrap_or(0);
            let path = format!("{base}.scale");
            let changed = ui.radio_group(&labels, &mut index);
            if changed && !self.fixed_note(ui, &path) {
                self.store.set_number(&path, SCALES[index].0);
            }
            if several {
                let enabled = self
                    .store
                    .config
                    .outputs
                    .get(&output.name)
                    .is_none_or(|o| o.enabled);
                self.toggle(ui, "Use this display", &format!("{base}.enabled"), enabled);
            }
        }
    }
}

impl Settings {
    /// "Brightness and color" (só com luz de fundo controlável, como num notebook).
    fn brightness_section(&mut self, ui: &mut Ui) {
        let Some(current) = self.brightness else {
            return;
        };
        ui.subheading("Brightness and color");
        let mut level = current as f64;
        if ui.slider("Change brightness", &mut level, 1.0, 100.0).changed {
            let percent = level.round().clamp(1.0, 100.0) as u8;
            self.brightness = Some(percent);
            clover_system::brightness::set_brightness_in_background(percent);
        }
        ui.space(8.0);
    }
}
