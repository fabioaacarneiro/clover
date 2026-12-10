//! Rede e Wi-Fi pelo `nmcli` (NetworkManager), no modo "terse" (`-t`): campos
//! separados por `:` (um `:` dentro do campo vem como `\:`).

use crate::{fake, fake_state, output, run, run_with_input};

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

/// As redes do modo de teste: Home (protegida), Office (protegida) e Cafe (aberta),
/// com a conectada marcada.
fn fake_networks() -> Vec<WifiNetwork> {
    let (connected, wifi_on) = fake_state::with(|s| (s.connected.clone(), s.wifi_on));
    if !wifi_on {
        return Vec::new();
    }
    let mut text = String::new();
    for (ssid, signal, security) in [("Home", 80, "WPA2"), ("Cafe", 45, ""), ("Office", 60, "WPA2")] {
        let mark = if connected.as_deref() == Some(ssid) {
            "*"
        } else {
            " "
        };
        text.push_str(&format!("{mark}:{ssid}:{signal}:{security}\n"));
    }
    parse_wifi_list(&text)
}

pub fn wifi_networks() -> Vec<WifiNetwork> {
    if fake() {
        return fake_networks();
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
        return match fake_networks().into_iter().find(|n| n.in_use) {
            Some(network) => Connection::Wifi(network.signal),
            None => Connection::Disconnected,
        };
    }
    let devices = output("nmcli", &["-t", "-f", "TYPE,STATE", "device"]);
    if devices.is_empty() {
        return Connection::Unknown;
    }
    parse_connection(&devices, &wifi_networks())
}

/// O NetworkManager está instalado (o `nmcli` roda)?
pub fn available() -> bool {
    if fake() {
        return true;
    }
    std::process::Command::new("nmcli")
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// `nmcli -t -f NAME,TYPE connection show` → os nomes dos perfis de Wi-Fi.
pub fn parse_known(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    for line in text.lines() {
        let fields = split_terse(line);
        if fields.len() >= 2 && fields[1].contains("wireless") {
            names.push(fields[0].clone());
        }
    }
    names
}

/// As redes Wi-Fi que o sistema já conhece (com a senha guardada): conectar nelas
/// não pede a senha de novo. No modo de teste, só "Home".
pub fn known_networks() -> Vec<String> {
    if fake() {
        return vec!["Home".to_string()];
    }
    parse_known(&output("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"]))
}

/// O Wi-Fi está ligado (o rádio)?
pub fn wifi_enabled() -> bool {
    if fake() {
        return fake_state::with(|s| s.wifi_on);
    }
    output("nmcli", &["radio", "wifi"]).trim() == "enabled"
}

pub fn set_wifi_enabled(on: bool) -> bool {
    if fake() {
        fake_state::with(|s| s.wifi_on = on);
    }
    run("nmcli", &["radio", "wifi", if on { "on" } else { "off" }])
}

/// Conecta a uma rede (senha vazia = rede aberta ou já conhecida). A senha vai pela
/// entrada padrão (`nmcli --ask` pergunta e lê de lá), e não na linha de comando,
/// onde qualquer um a veria na lista de processos. No modo de teste, a senha
/// "wrong" falha (para testar o aviso de senha errada).
pub fn connect_wifi(ssid: &str, password: &str) -> bool {
    let ok = if password.is_empty() {
        run("nmcli", &["device", "wifi", "connect", ssid])
    } else {
        run_with_input("nmcli", &["--ask", "device", "wifi", "connect", ssid], password)
    };
    if fake() {
        let accepted = password != "wrong";
        if accepted {
            fake_state::with(|s| s.connected = Some(ssid.to_string()));
        }
        return ok && accepted;
    }
    ok
}

/// Desconecta da rede `ssid` (o perfil do NetworkManager tem o nome da rede).
pub fn disconnect_wifi(ssid: &str) -> bool {
    if fake() {
        fake_state::with(|s| s.connected = None);
    }
    run("nmcli", &["connection", "down", "id", ssid])
}

/// `nmcli -t -f WIFI,WWAN radio all` → (Wi-Fi ligado, rede móvel ligada).
pub fn parse_radio_all(text: &str) -> Option<(bool, bool)> {
    let line = text.lines().next()?;
    let fields = split_terse(line);
    let on = |i: usize| fields.get(i).is_some_and(|f| f == "enabled");
    if fields.len() < 2 {
        return None;
    }
    Some((on(0), on(1)))
}

/// Modo avião: os rádios do NetworkManager (Wi-Fi e rede móvel) desligados.
pub fn airplane_mode() -> bool {
    if fake() {
        return fake_state::with(|s| s.airplane);
    }
    let text = output("nmcli", &["-t", "-f", "WIFI,WWAN", "radio", "all"]);
    matches!(parse_radio_all(&text), Some((false, false)))
}

/// Liga ou desliga o modo avião: todos os rádios do NetworkManager e o Bluetooth.
pub fn set_airplane_mode(on: bool) -> bool {
    if fake() {
        fake_state::with(|s| {
            s.airplane = on;
            s.wifi_on = !on;
        });
    }
    let radios = run("nmcli", &["radio", "all", if on { "off" } else { "on" }]);
    let bluetooth = crate::bluetooth::set_powered(!on);
    radios && bluetooth
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_networks_are_the_wifi_profiles() {
        let text = "Home:802-11-wireless\nWired connection 1:802-3-ethernet\nCafe\\:2:802-11-wireless\n";
        assert_eq!(parse_known(text), vec!["Home".to_string(), "Cafe:2".to_string()]);
    }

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
    fn radio_all() {
        assert_eq!(parse_radio_all("enabled:enabled\n"), Some((true, true)));
        assert_eq!(parse_radio_all("disabled:disabled\n"), Some((false, false)));
        assert_eq!(parse_radio_all("enabled:disabled"), Some((true, false)));
        assert_eq!(parse_radio_all(""), None);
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
