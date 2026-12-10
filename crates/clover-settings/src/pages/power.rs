//! Energia (Power & sleep): depois de quanto tempo sem uso a tela apaga e o computador
//! suspende, na tomada e na bateria (as chaves `power.*` do `config.lua`). Os itens
//! "On battery power" só aparecem em computador com bateria.

use clover_ui::Ui;

use crate::Settings;

/// Os tempos da lista, em minutos, como no Windows 10 (0 = "Never", sempre no fim).
pub const TIMES: [u32; 15] = [1, 2, 3, 5, 10, 15, 20, 25, 30, 60, 120, 180, 240, 300, 0];

/// O texto de um tempo: "1 minute", "5 minutes", "1 hour", "2 hours", "Never". Um
/// valor que não dá horas inteiras fica em minutos ("90 minutes").
pub fn time_label(minutes: u32) -> String {
    match minutes {
        0 => "Never".into(),
        1 => "1 minute".into(),
        60 => "1 hour".into(),
        m if m % 60 == 0 => format!("{} hours", m / 60),
        m => format!("{m} minutes"),
    }
}

/// As opções da lista para o valor atual: as de `TIMES` e, se o valor veio de fora
/// da lista (`config.lua` com 7), ele também, no lugar pela ordem (antes do "Never").
pub fn time_options(current: u32) -> Vec<u32> {
    let mut options: Vec<u32> = TIMES.to_vec();
    if !options.contains(&current) {
        let position = options
            .iter()
            .position(|&m| m == 0 || m > current)
            .unwrap_or(options.len());
        options.insert(position, current);
    }
    options
}

impl Settings {
    pub fn page_power(&mut self, ui: &mut Ui) {
        let power = self.store.config.power;
        ui.subheading("Screen");
        self.power_time(
            ui,
            "When plugged in, turn off after",
            "power.plugged_in.screen_off",
            power.plugged_in.screen_off,
        );
        if self.has_battery {
            self.power_time(
                ui,
                "On battery power, turn off after",
                "power.on_battery.screen_off",
                power.on_battery.screen_off,
            );
        }
        ui.subheading("Sleep");
        self.power_time(
            ui,
            "When plugged in, PC goes to sleep after",
            "power.plugged_in.sleep",
            power.plugged_in.sleep,
        );
        if self.has_battery {
            self.power_time(
                ui,
                "On battery power, PC goes to sleep after",
                "power.on_battery.sleep",
                power.on_battery.sleep,
            );
        }
    }

    /// Uma lista de tempos ligada a uma chave `power.*` do `settings.lua`.
    fn power_time(&mut self, ui: &mut Ui, label: &str, path: &str, current: i32) {
        ui.label(label);
        let current = current.max(0) as u32;
        let options = time_options(current);
        let labels: Vec<String> = options.iter().map(|&m| time_label(m)).collect();
        let mut index = options.iter().position(|&m| m == current).unwrap_or(0);
        let changed = ui.dropdown(path, &labels, &mut index);
        let fixed = self.fixed_note(ui, path);
        if changed && !fixed {
            self.store.set_number(path, options[index] as f64);
        }
        ui.space(8.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn textos_dos_tempos() {
        assert_eq!(time_label(1), "1 minute");
        assert_eq!(time_label(5), "5 minutes");
        assert_eq!(time_label(60), "1 hour");
        assert_eq!(time_label(300), "5 hours");
        assert_eq!(time_label(90), "90 minutes");
        assert_eq!(time_label(0), "Never");
    }

    #[test]
    fn lista_com_o_valor_de_fora() {
        assert_eq!(time_options(5), TIMES.to_vec());
        let options = time_options(7);
        assert_eq!(&options[..5], &[1, 2, 3, 5, 7]);
        assert_eq!(options.last(), Some(&0));
        // Maior que todos: antes do "Never".
        let options = time_options(600);
        assert_eq!(&options[options.len() - 2..], &[600, 0]);
    }
}
