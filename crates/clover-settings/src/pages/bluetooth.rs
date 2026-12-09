//! Bluetooth: liga/desliga e conecta os aparelhos pareados.

use clover_system::bluetooth;
use clover_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn refresh_bluetooth(&mut self) {
        self.bluetooth
            .load(|| (bluetooth::powered(), bluetooth::devices()));
    }

    pub fn page_bluetooth(&mut self, ui: &mut Ui) {
        let Some((powered, devices)) = self.bluetooth.value.clone() else {
            ui.label_dim("Reading Bluetooth...");
            return;
        };
        let Some(powered) = powered else {
            ui.label_dim("No Bluetooth adapter found.");
            return;
        };
        ui.subheading("Bluetooth");
        let mut on = powered;
        if ui.toggle("Bluetooth", &mut on).changed {
            std::thread::spawn(move || bluetooth::set_powered(on));
            if let Some(value) = self.bluetooth.value.as_mut() {
                value.0 = Some(on);
            }
        }
        if !on {
            return;
        }
        ui.subheading("Paired devices");
        if devices.is_empty() {
            ui.label_dim("No paired devices. Pair new ones with bluetoothctl for now.");
        }
        for device in devices {
            ui.row(|ui| {
                let label = if device.connected { "Disconnect" } else { "Connect" };
                if ui.button(label).clicked {
                    let (address, connect) = (device.address.clone(), !device.connected);
                    std::thread::spawn(move || bluetooth::set_connected(&address, connect));
                }
                ui.label(&device.name);
                if device.connected {
                    ui.label_dim("Connected");
                }
            });
        }
    }
}
