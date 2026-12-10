//! Bluetooth pelo `bluetoothctl` (BlueZ).

use crate::{fake, fake_state, output, run};

/// Um aparelho pareado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub address: String,
    pub name: String,
    pub connected: bool,
}

/// `bluetoothctl show` → ligado? (`None` = sem adaptador).
pub fn parse_powered(show: &str) -> Option<bool> {
    let line = show.lines().find(|l| l.trim_start().starts_with("Powered:"))?;
    Some(line.contains("yes"))
}

/// `bluetoothctl devices ...` → `Device AA:BB:CC:DD:EE:FF Nome do aparelho`.
pub fn parse_devices(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let rest = line.strip_prefix("Device ")?;
            let (address, name) = rest.split_once(' ')?;
            Some((address.to_string(), name.to_string()))
        })
        .collect()
}

pub fn powered() -> Option<bool> {
    if fake() {
        return Some(fake_state::with(|s| s.bluetooth_on));
    }
    parse_powered(&output("bluetoothctl", &["show"]))
}

pub fn set_powered(on: bool) -> bool {
    if fake() {
        fake_state::with(|s| s.bluetooth_on = on);
    }
    run("bluetoothctl", &["power", if on { "on" } else { "off" }])
}

/// Os aparelhos pareados e quais estão conectados.
pub fn devices() -> Vec<Device> {
    if fake() {
        return vec![
            Device {
                address: "11:22:33:44:55:66".into(),
                name: "Headphones".into(),
                connected: true,
            },
            Device {
                address: "AA:BB:CC:DD:EE:FF".into(),
                name: "Keyboard".into(),
                connected: false,
            },
        ];
    }
    let paired = parse_devices(&output("bluetoothctl", &["devices", "Paired"]));
    let connected = parse_devices(&output("bluetoothctl", &["devices", "Connected"]));
    paired
        .into_iter()
        .map(|(address, name)| {
            let is_connected = connected.iter().any(|(a, _)| *a == address);
            Device {
                address,
                name,
                connected: is_connected,
            }
        })
        .collect()
}

pub fn set_connected(address: &str, connect: bool) -> bool {
    run(
        "bluetoothctl",
        &[if connect { "connect" } else { "disconnect" }, address],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        assert_eq!(
            parse_powered("Controller C0:35 (public)\n\tPowered: yes\n"),
            Some(true)
        );
        assert_eq!(parse_powered("\tPowered: no\n"), Some(false));
        assert_eq!(parse_powered("No default controller available\n"), None);
        let list = parse_devices("Device 11:22:33:44:55:66 My Headphones\nsomething else\n");
        assert_eq!(
            list,
            vec![("11:22:33:44:55:66".to_string(), "My Headphones".to_string())]
        );
    }
}
