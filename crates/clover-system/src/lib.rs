//! O estado do sistema para o painel e as Configurações (decisão D17), pelas
//! ferramentas que já vêm com cada serviço:
//! - `network.rs`: rede e Wi-Fi (`nmcli`, do NetworkManager);
//! - `bluetooth.rs`: Bluetooth (`bluetoothctl`, do BlueZ);
//! - `audio.rs`: volume (`wpctl`, do PipeWire);
//! - `battery.rs`: bateria (`/sys/class/power_supply`);
//! - `users.rs`: as contas de pessoas (`/etc/passwd`);
//! - `pam.rs`: conferir a senha da conta (bloqueio de tela).
//!
//! Ler a saída das ferramentas é feito em funções puras (testadas com saídas de
//! exemplo). Com `CLOVER_SYSTEM_BACKEND=fake` (testes), nada do sistema é lido nem
//! mudado: os valores são inventados e as ações viram linhas em `~/system.log`.

pub mod audio;
pub mod battery;
pub mod bluetooth;
pub mod fake_state;
pub mod network;
pub mod pam;
pub mod users;

use std::process::Command;

/// Testes: nada de mexer na rede, no Bluetooth ou no som de verdade.
pub fn fake() -> bool {
    std::env::var("CLOVER_SYSTEM_BACKEND").as_deref() == Ok("fake")
}

/// Roda uma ferramenta e devolve o que ela escreveu (vazio se não existir).
pub fn output(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

/// Roda uma ação. No modo de teste só anota em `~/system.log`. Devolve se deu certo.
pub fn run(program: &str, args: &[&str]) -> bool {
    if fake() {
        let log = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("system.log");
        let line = format!("{program} {}\n", args.join(" "));
        let old = std::fs::read_to_string(&log).unwrap_or_default();
        return std::fs::write(log, old + &line).is_ok();
    }
    Command::new(program)
        .args(args)
        .status()
        .is_ok_and(|s| s.success())
}

/// Roda uma ação passando `input` pela entrada padrão (uma senha, que assim não
/// aparece na lista de processos). No modo de teste anota em `~/system.log` só o
/// comando e o tamanho do texto, nunca o texto.
pub fn run_with_input(program: &str, args: &[&str], input: &str) -> bool {
    if fake() {
        let mut logged: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        logged.push(format!("<stdin: {} characters>", input.chars().count()));
        let logged: Vec<&str> = logged.iter().map(|a| a.as_str()).collect();
        return run(program, &logged);
    }
    use std::io::Write;
    let child = Command::new(program)
        .args(args)
        .stdin(std::process::Stdio::piped())
        .spawn();
    let Ok(mut child) = child else {
        return false;
    };
    if let Some(mut stdin) = child.stdin.take() {
        let _ = writeln!(stdin, "{input}");
    }
    child.wait().is_ok_and(|s| s.success())
}

/// Tudo o que o painel mostra, lido de uma vez.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub network: network::Connection,
    /// `None` = sem adaptador Bluetooth.
    pub bluetooth: Option<bool>,
    /// Volume (0.0 a 1.0+) e se está mudo; `None` = sem PipeWire.
    pub volume: Option<(f32, bool)>,
    pub battery: Option<battery::Battery>,
    /// Modo avião (Wi-Fi e rádios desligados pelo `nmcli radio all off`).
    pub airplane: bool,
    /// O rádio do Wi-Fi está ligado (o botão rápido "Network" da Central de Ações).
    pub wifi_on: bool,
}

/// Lê tudo (alguns comandos levam um instante: chamar fora da linha da tela).
pub fn read_status() -> Status {
    Status {
        network: network::connection(),
        bluetooth: bluetooth::powered(),
        volume: audio::volume(),
        battery: battery::read(std::path::Path::new("/sys/class/power_supply")),
        airplane: network::airplane_mode(),
        wifi_on: network::wifi_enabled(),
    }
}
