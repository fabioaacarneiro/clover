//! Brilho da tela (luz de fundo do notebook).
//!
//! Ler é fácil: o kernel mostra o valor em `/sys/class/backlight/<aparelho>/brightness`
//! (de 0 até `max_brightness`). Gravar ali precisa de root ou de uma regra do udev, então
//! a gravação vai pelo `brightnessctl`, que as distros instalam com a permissão certa
//! (grupo `video` ou logind).
//!
//! Um computador pode ter mais de um aparelho de luz de fundo. Escolhemos como o
//! `brightnessctl` e o GNOME: primeiro o do firmware (ACPI), depois o da plataforma,
//! por último o "raw" (o controle direto da placa de vídeo).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::{fake, run};

/// Onde o kernel lista os aparelhos de luz de fundo.
pub const BACKLIGHT_DIR: &str = "/sys/class/backlight";

/// O menor brilho permitido pelas teclas e pelas Configurações: 0% apagaria a tela.
pub const MIN_PERCENT: u8 = 1;

/// Preferência de cada tipo (`/sys/class/backlight/*/type`): menor = melhor.
fn type_rank(kind: &str) -> u8 {
    match kind.trim() {
        "firmware" => 0,
        "platform" => 1,
        "raw" => 2,
        _ => 3,
    }
}

/// Escolhe o aparelho entre os pares `(nome, tipo)`. Empate: o primeiro nome em ordem
/// alfabética (a ordem do diretório muda de uma máquina para outra).
pub fn choose_device(devices: &[(String, String)]) -> Option<String> {
    let mut best: Option<&(String, String)> = None;
    for device in devices {
        let better = match best {
            None => true,
            Some(current) => {
                let rank = type_rank(&device.1);
                let current_rank = type_rank(&current.1);
                rank < current_rank || (rank == current_rank && device.0 < current.0)
            }
        };
        if better {
            best = Some(device);
        }
    }
    best.map(|(name, _)| name.clone())
}

/// `brightness` e `max_brightness` → porcentagem arredondada (de 0 a 100).
pub fn percent(value: u64, max: u64) -> u8 {
    if max == 0 {
        return 0;
    }
    let percent = (value as f64 * 100.0 / max as f64).round();
    percent.clamp(0.0, 100.0) as u8
}

/// Um passo das teclas (`+10` ou `-10`) a partir de `current`, sem sair de 1–100.
pub fn step(current: u8, delta: i32) -> u8 {
    let next = current as i32 + delta;
    next.clamp(MIN_PERCENT as i32, 100) as u8
}

/// Lê um número de um arquivo do `/sys`.
fn read_number(path: &Path) -> Option<u64> {
    std::fs::read_to_string(path).ok()?.trim().parse().ok()
}

/// O aparelho escolhido dentro de `dir` (`None` = o computador não tem luz de fundo).
pub fn device_in(dir: &Path) -> Option<String> {
    let mut devices = Vec::new();
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let kind = std::fs::read_to_string(entry.path().join("type")).unwrap_or_default();
        devices.push((name, kind));
    }
    choose_device(&devices)
}

/// O brilho atual em porcentagem, lido de `dir`.
pub fn read_in(dir: &Path) -> Option<u8> {
    let device: PathBuf = dir.join(device_in(dir)?);
    let value = read_number(&device.join("brightness"))?;
    let max = read_number(&device.join("max_brightness"))?;
    Some(percent(value, max))
}

/// O brilho atual (`None` = sem luz de fundo controlável).
pub fn brightness() -> Option<u8> {
    if fake() {
        return crate::fake_state::with(|s| s.brightness);
    }
    read_in(Path::new(BACKLIGHT_DIR))
}

/// Grava o brilho agora (espera o `brightnessctl` terminar).
pub fn set_brightness(percent: u8) -> bool {
    let percent = percent.clamp(MIN_PERCENT, 100);
    if fake() {
        crate::fake_state::with(|s| {
            if s.brightness.is_some() {
                s.brightness = Some(percent);
            }
        });
        return run("brightnessctl", &["set", &format!("{percent}%")]);
    }
    let Some(device) = device_in(Path::new(BACKLIGHT_DIR)) else {
        return false;
    };
    let ok = run("brightnessctl", &["-d", &device, "set", &format!("{percent}%")]);
    if !ok {
        crate::warn_once(
            "brightness-failed",
            "brightness: brightnessctl failed; is the user in the video group?",
        );
    }
    ok
}

/// O gravador do brilho: o valor que falta gravar e se a thread dele está rodando
/// (a mesma ideia do volume em `audio.rs`: segurar a tecla pede muitas mudanças, e
/// uma thread só grava sempre a mais nova, em ordem).
struct BrightnessWriter {
    pending: Option<u8>,
    running: bool,
}

static BRIGHTNESS_WRITER: Mutex<BrightnessWriter> = Mutex::new(BrightnessWriter {
    pending: None,
    running: false,
});

/// Muda o brilho sem travar quem chama.
pub fn set_brightness_in_background(percent: u8) {
    let mut writer = BRIGHTNESS_WRITER.lock().unwrap_or_else(|e| e.into_inner());
    writer.pending = Some(percent);
    if writer.running {
        return;
    }
    writer.running = true;
    drop(writer);
    std::thread::spawn(|| {
        loop {
            let next = {
                let mut writer = BRIGHTNESS_WRITER.lock().unwrap_or_else(|e| e.into_inner());
                match writer.pending.take() {
                    Some(value) => value,
                    None => {
                        writer.running = false;
                        return;
                    }
                }
            };
            set_brightness(next);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(name: &str, kind: &str) -> (String, String) {
        (name.to_string(), kind.to_string())
    }

    #[test]
    fn firmware_wins() {
        let devices = vec![
            pair("intel_backlight", "raw\n"),
            pair("acpi_video0", "firmware\n"),
            pair("platform_x", "platform"),
        ];
        assert_eq!(choose_device(&devices), Some("acpi_video0".into()));
        assert_eq!(choose_device(&devices[..1]), Some("intel_backlight".into()));
        assert_eq!(choose_device(&[]), None);
    }

    #[test]
    fn same_type_takes_first_name() {
        let devices = vec![pair("b", "raw"), pair("a", "raw")];
        assert_eq!(choose_device(&devices), Some("a".into()));
    }

    #[test]
    fn percent_rounds() {
        assert_eq!(percent(0, 255), 0);
        assert_eq!(percent(128, 255), 50);
        assert_eq!(percent(255, 255), 100);
        assert_eq!(percent(10, 0), 0);
        assert_eq!(percent(300, 255), 100);
    }

    #[test]
    fn step_never_reaches_zero() {
        assert_eq!(step(50, 10), 60);
        assert_eq!(step(5, -10), 1);
        assert_eq!(step(1, -10), 1);
        assert_eq!(step(95, 10), 100);
    }

    #[test]
    fn reads_a_fake_sys_dir() {
        let dir = tempfile::tempdir().unwrap();
        let device = dir.path().join("intel_backlight");
        std::fs::create_dir(&device).unwrap();
        std::fs::write(device.join("type"), "raw\n").unwrap();
        std::fs::write(device.join("brightness"), "600\n").unwrap();
        std::fs::write(device.join("max_brightness"), "1200\n").unwrap();
        assert_eq!(device_in(dir.path()), Some("intel_backlight".into()));
        assert_eq!(read_in(dir.path()), Some(50));
    }

    #[test]
    fn empty_sys_dir_has_no_backlight() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read_in(dir.path()), None);
        assert_eq!(read_in(&dir.path().join("missing")), None);
    }
}
