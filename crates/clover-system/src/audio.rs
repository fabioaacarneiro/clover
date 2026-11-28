//! Volume pelo `wpctl` (PipeWire), na saída de som padrão.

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
        return Some((0.5, false));
    }
    parse_volume(&output("wpctl", &["get-volume", SINK]))
}

/// Volume de 0.0 a 1.0.
pub fn set_volume(value: f32) -> bool {
    let value = format!("{:.2}", value.clamp(0.0, 1.0));
    run("wpctl", &["set-volume", SINK, &value])
}

pub fn toggle_mute() -> bool {
    run("wpctl", &["set-mute", SINK, "toggle"])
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
