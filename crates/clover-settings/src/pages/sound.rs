//! Som: volume e mudo da saída padrão (PipeWire, pelo `clover-system`).

use clover_system::audio;
use clover_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn page_sound(&mut self, ui: &mut Ui) {
        let Some((value, muted)) = self.volume else {
            ui.label_dim("No sound output found (PipeWire).");
            return;
        };
        ui.subheading("Output");
        let mut level = (value as f64 * 100.0).round();
        if ui.slider("Master volume", &mut level, 0.0, 100.0).changed {
            let new = (level / 100.0) as f32;
            self.volume = Some((new, muted));
            std::thread::spawn(move || audio::set_volume(new));
        }
        let mut is_muted = muted;
        if ui.toggle("Mute", &mut is_muted).changed {
            self.volume = Some((value, is_muted));
            std::thread::spawn(audio::toggle_mute);
        }
    }
}
