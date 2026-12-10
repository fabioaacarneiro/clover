//! Volume pelo `wpctl` (PipeWire), na saída de som padrão.

use std::sync::Mutex;

use crate::{fake, output, run};

const SINK: &str = "@DEFAULT_AUDIO_SINK@";

/// `wpctl get-volume` → `Volume: 0.45` ou `Volume: 0.45 [MUTED]`.
pub fn parse_volume(text: &str) -> Option<(f32, bool)> {
    let rest = text.trim().strip_prefix("Volume:")?;
    let value = rest.split_whitespace().next()?.parse().ok()?;
    Some((value, rest.contains("[MUTED]")))
}

pub fn volume() -> Option<(f32, bool)> {
    if fake() {
        return Some(crate::fake_state::with(|s| (s.volume, s.muted)));
    }
    parse_volume(&output("wpctl", &["get-volume", SINK]))
}

/// Volume de 0.0 a 1.0.
pub fn set_volume(value: f32) -> bool {
    if fake() {
        crate::fake_state::with(|s| s.volume = value.clamp(0.0, 1.0));
    }
    let value = format!("{:.2}", value.clamp(0.0, 1.0));
    run("wpctl", &["set-volume", SINK, &value])
}

/// O gravador do volume: o valor que ainda falta gravar e se a thread dele está rodando.
struct VolumeWriter {
    pending: Option<f32>,
    running: bool,
}

static VOLUME_WRITER: Mutex<VolumeWriter> = Mutex::new(VolumeWriter {
    pending: None,
    running: false,
});

/// Muda o volume sem travar quem chama. Arrastar um controle pede dezenas de mudanças
/// por segundo: uma thread só grava, sempre o valor mais novo e em ordem (com uma
/// thread por mudança, elas terminavam fora de ordem e o volume final podia ser outro).
pub fn set_volume_in_background(value: f32) {
    let mut writer = VOLUME_WRITER.lock().unwrap_or_else(|e| e.into_inner());
    writer.pending = Some(value);
    if writer.running {
        return;
    }
    writer.running = true;
    drop(writer);
    std::thread::spawn(|| {
        loop {
            let next = {
                let mut writer = VOLUME_WRITER.lock().unwrap_or_else(|e| e.into_inner());
                match writer.pending.take() {
                    Some(value) => value,
                    None => {
                        writer.running = false;
                        return;
                    }
                }
            };
            set_volume(next);
        }
    });
}

pub fn toggle_mute() -> bool {
    if fake() {
        crate::fake_state::with(|s| s.muted = !s.muted);
    }
    run("wpctl", &["set-mute", SINK, "toggle"])
}

/// Liga ou desliga o mudo, sem trocar se já está como pedido.
pub fn set_mute(muted: bool) -> bool {
    if fake() {
        crate::fake_state::with(|s| s.muted = muted);
    }
    let value = if muted { "1" } else { "0" };
    run("wpctl", &["set-mute", SINK, value])
}

/// Liga e desliga o mudo do microfone (a entrada de som padrão).
pub fn toggle_mic_mute() -> bool {
    run("wpctl", &["set-mute", "@DEFAULT_AUDIO_SOURCE@", "toggle"])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parsing() {
        assert_eq!(parse_volume("Volume: 0.45\n"), Some((0.45, false)));
        assert_eq!(parse_volume("Volume: 1.00 [MUTED]"), Some((1.0, true)));
        assert_eq!(parse_volume(""), None);
    }
}
