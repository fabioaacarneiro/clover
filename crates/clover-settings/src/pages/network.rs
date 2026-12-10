//! Rede e Internet, em duas páginas como no Windows 10: Status (a conexão atual) e
//! Wi-Fi (liga/desliga, lista as redes e conecta, com senha).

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

    pub fn page_status(&mut self, ui: &mut Ui) {
        let Some((connection, _, _)) = self.wifi.value.clone() else {
            ui.label_dim("Reading the network status...");
            return;
        };
        ui.subheading("Network status");
        let status = match connection {
            Connection::Unknown => "NetworkManager is not available.".to_string(),
            Connection::Disconnected => "Not connected".to_string(),
            Connection::Ethernet => "Connected (Ethernet)".to_string(),
            Connection::Wifi(signal) => format!("Connected (Wi-Fi, signal {signal}%)"),
        };
        ui.label(&status);
    }

    pub fn page_wifi(&mut self, ui: &mut Ui) {
        let Some((_, enabled, networks)) = self.wifi.value.clone() else {
            ui.label_dim("Looking for networks...");
            return;
        };
        ui.subheading("Wi-Fi");
        let mut on = enabled;
        if ui.toggle("Wi-Fi", &mut on).changed {
            if let Some(value) = self.wifi.value.as_mut() {
                value.1 = on;
            }
            // Liga (ou desliga) e já lê a lista de novo: ao ligar, as redes só
            // aparecem depois que o Wi-Fi procura (uns segundos).
            self.wifi.load(move || {
                network::set_wifi_enabled(on);
                if on && !clover_system::fake() {
                    std::thread::sleep(std::time::Duration::from_secs(3));
                }
                (
                    network::connection(),
                    network::wifi_enabled(),
                    network::wifi_networks(),
                )
            });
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
        ui.subheading("Available networks");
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
