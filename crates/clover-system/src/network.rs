//! Rede e Wi-Fi pelo `nmcli` (NetworkManager), no modo "terse" (`-t`): campos
//! separados por `:` (um `:` dentro do campo vem como `\:`).

use crate::{fake, output, run};

/// Como o computador está ligado à rede.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Connection {
    /// Sem NetworkManager (não dá para saber).
    #[default]
    Unknown,
    Disconnected,
    Ethernet,
    /// Wi-Fi, com a força do sinal (0–100).
    Wifi(u8),
}

/// Uma rede Wi-Fi da lista.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WifiNetwork {
    pub ssid: String,
    pub signal: u8,
    pub secured: bool,
    pub in_use: bool,
}

/// Separa uma linha do `nmcli -t` nos `:` que não são `\:`.
pub fn split_terse(line: &str) -> Vec<String> {
    let mut fields = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let Some(next) = chars.next() {
                    fields.last_mut().expect("sempre há um campo").push(next);
                }
            }
            ':' => fields.push(String::new()),
            c => fields.last_mut().expect("sempre há um campo").push(c),
        }
    }
    fields
}

/// `nmcli -t -f TYPE,STATE device` + a lista do Wi-Fi → a conexão principal.
/// O cabo vence o Wi-Fi (como o Windows mostra).
pub fn parse_connection(devices: &str, wifi_list: &[WifiNetwork]) -> Connection {
    let mut wifi = false;
    let mut any = false;
    for line in devices.lines() {
        let f = split_terse(line);
        if f.len() < 2 {
            continue;
        }
        any = true;
        if f[1] != "connected" {
            continue;
        }
        match f[0].as_str() {
            "ethernet" => return Connection::Ethernet,
            "wifi" => wifi = true,
            _ => {}
        }
    }
    if wifi {
        let signal = wifi_list
            .iter()
            .find(|n| n.in_use)
            .map(|n| n.signal)
            .unwrap_or(100);
        return Connection::Wifi(signal);
    }
    if any {
        Connection::Disconnected
    } else {
        Connection::Unknown
    }
}

/// `nmcli -t -f IN-USE,SSID,SIGNAL,SECURITY device wifi list` → redes (sem repetir o
/// mesmo nome; redes sem nome ficam de fora), da mais forte para a mais fraca.
pub fn parse_wifi_list(text: &str) -> Vec<WifiNetwork> {
    let mut out: Vec<WifiNetwork> = Vec::new();
    for line in text.lines() {
        let f = split_terse(line);
        if f.len() < 4 || f[1].is_empty() {
            continue;
        }
        let network = WifiNetwork {
            ssid: f[1].clone(),
            signal: f[2].parse().unwrap_or(0),
            secured: !f[3].is_empty() && f[3] != "--",
            in_use: f[0] == "*",
        };
        match out.iter_mut().find(|n| n.ssid == network.ssid) {
            Some(existing) => {
                existing.in_use |= network.in_use;
                existing.signal = existing.signal.max(network.signal);
            }
            None => out.push(network),
        }
    }
    out.sort_by(|a, b| b.in_use.cmp(&a.in_use).then(b.signal.cmp(&a.signal)));
    out
}

pub fn wifi_networks() -> Vec<WifiNetwork> {
    if fake() {
        return parse_wifi_list("*:Home:80:WPA2\n :Cafe:45:\n :Office:60:WPA2\n");
    }
    parse_wifi_list(&output(
        "nmcli",
        &[
            "-t",
            "-f",
            "IN-USE,SSID,SIGNAL,SECURITY",
            "device",
            "wifi",
            "list",
        ],
    ))
}

pub fn connection() -> Connection {
    if fake() {
        return Connection::Wifi(80);
    }
    let devices = output("nmcli", &["-t", "-f", "TYPE,STATE", "device"]);
    if devices.is_empty() {
        return Connection::Unknown;
    }
    parse_connection(&devices, &wifi_networks())
}

/// O Wi-Fi está ligado (o rádio)?
pub fn wifi_enabled() -> bool {
    if fake() {
        return true;
    }
    output("nmcli", &["radio", "wifi"]).trim() == "enabled"
}

pub fn set_wifi_enabled(on: bool) -> bool {
    run("nmcli", &["radio", "wifi", if on { "on" } else { "off" }])
}

/// Conecta a uma rede (senha vazia = rede aberta ou já conhecida).
pub fn connect_wifi(ssid: &str, password: &str) -> bool {
    if password.is_empty() {
        run("nmcli", &["device", "wifi", "connect", ssid])
    } else {
        run(
            "nmcli",
            &["device", "wifi", "connect", ssid, "password", password],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terse() {
        assert_eq!(
            split_terse("wifi:connected:My\\:Net"),
            vec!["wifi", "connected", "My:Net"]
        );
        assert_eq!(split_terse(" :Cafe:45:"), vec![" ", "Cafe", "45", ""]);
    }

    #[test]
    fn wifi_list() {
        let list =
            parse_wifi_list(" :Cafe:45:\n*:Home:80:WPA2\n :Home:60:WPA2\n :::WPA2\n :Office:90:WPA1 WPA2\n");
        let names: Vec<&str> = list.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(names, vec!["Home", "Office", "Cafe"]);
        assert!(list[0].in_use && list[0].secured && list[0].signal == 80);
        assert!(!list[2].secured);
    }

    #[test]
    fn connection_kind() {
        let wifi = parse_wifi_list("*:Home:72:WPA2\n");
        assert_eq!(
            parse_connection("ethernet:connected\nwifi:connected\n", &wifi),
            Connection::Ethernet
        );
        assert_eq!(
            parse_connection("ethernet:unavailable\nwifi:connected\n", &wifi),
            Connection::Wifi(72)
        );
        assert_eq!(
            parse_connection("wifi:disconnected\n", &wifi),
            Connection::Disconnected
        );
        assert_eq!(parse_connection("", &wifi), Connection::Unknown);
    }
}
