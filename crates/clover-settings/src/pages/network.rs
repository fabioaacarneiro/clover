//! Rede e Internet: liga/desliga o Wi-Fi, lista as redes e conecta (com senha).

use clover_system::network::{self, Connection};
use clover_ui::Ui;

use crate::Settings;

impl Settings {
    /// Lê (em segundo plano) o estado e a lista de redes.
    pub fn refresh_network(&mut self) {
        self.wifi.load(|| {
            (
                network::connection(),
                network::wifi_enabled(),
                network::wifi_networks(),
            )
        });
    }

    pub fn page_network(&mut self, ui: &mut Ui) {
        let Some((connection, enabled, networks)) = self.wifi.value.clone() else {
            ui.label_dim("Looking for networks...");
            return;
        };
        ui.subheading("Status");
        let status = match connection {
            Connection::Unknown => "NetworkManager is not available.".to_string(),
            Connection::Disconnected => "Not connected".to_string(),
            Connection::Ethernet => "Connected (Ethernet)".to_string(),
            Connection::Wifi(signal) => format!("Connected (Wi-Fi, signal {signal}%)"),
        };
        ui.label(&status);

        ui.subheading("Wi-Fi");
        let mut on = enabled;
        if ui.toggle("Wi-Fi", &mut on).changed {
            std::thread::spawn(move || network::set_wifi_enabled(on));
            if let Some(value) = self.wifi.value.as_mut() {
                value.1 = on;
            }
        }
        if !on {
            return;
        }
        if ui.button("Refresh").clicked && !self.wifi.loading() {
            self.refresh_network();
        }
        if let Some(message) = &self.network_message {
            ui.label_dim(&message.clone());
        }
        for net in networks {
            let lock = if net.secured { "Secured" } else { "Open" };
            let state = if net.in_use { " \u{2014} Connected" } else { "" };
            ui.row(|ui| {
                ui.label(&net.ssid);
                ui.label_dim(&format!("{lock}, {}%{state}", net.signal));
                if !net.in_use && ui.button("Connect").clicked {
                    self.chosen_network = Some(net.ssid.clone());
                    self.password.clear();
                }
            });
            // A rede escolhida pede a senha logo abaixo dela.
            if self.chosen_network.as_deref() == Some(net.ssid.as_str()) {
                if net.secured {
                    ui.password_input("wifi-password", &mut self.password, "Network security key");
                }
                if ui.accent_button("Connect now").clicked {
                    let (ssid, password) = (net.ssid.clone(), self.password.clone());
                    self.network_message = Some(format!("Connecting to {ssid}..."));
                    self.chosen_network = None;
                    self.connecting
                        .load(move || network::connect_wifi(&ssid, &password));
                }
            }
        }
    }
}
