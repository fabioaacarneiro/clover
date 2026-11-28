//! Os monitores, como o compositor os vê, para a página "Display" das Configurações.
//!
//! O compositor escreve `$XDG_RUNTIME_DIR/clover-outputs-<WAYLAND_DISPLAY>`, uma linha
//! por monitor (texto simples, fácil de conferir na mão):
//!
//! ```text
//! eDP-1|1920x1080@60|1.25|0,0|1920x1080@60,1680x1050@60,1280x720@60
//! ```
//! (nome | modo atual | escala | posição | modos disponíveis)

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub struct OutputInfo {
    pub name: String,
    pub mode: String,
    pub scale: f64,
    pub position: (i32, i32),
    pub modes: Vec<String>,
}

/// O arquivo para o clover deste `WAYLAND_DISPLAY`.
pub fn path_for(wayland_display: &str) -> Option<PathBuf> {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")?;
    Some(PathBuf::from(dir).join(format!("clover-outputs-{wayland_display}")))
}

/// Uma linha por monitor.
pub fn to_text(outputs: &[OutputInfo]) -> String {
    let mut text = String::new();
    for o in outputs {
        text.push_str(&format!(
            "{}|{}|{}|{},{}|{}\n",
            o.name,
            o.mode,
            o.scale,
            o.position.0,
            o.position.1,
            o.modes.join(",")
        ));
    }
    text
}

pub fn parse(text: &str) -> Vec<OutputInfo> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split('|').collect();
            if f.len() < 5 {
                return None;
            }
            let (x, y) = f[3].split_once(',')?;
            Some(OutputInfo {
                name: f[0].to_string(),
                mode: f[1].to_string(),
                scale: f[2].parse().unwrap_or(1.0),
                position: (x.parse().unwrap_or(0), y.parse().unwrap_or(0)),
                modes: f[4]
                    .split(',')
                    .filter(|m| !m.is_empty())
                    .map(String::from)
                    .collect(),
            })
        })
        .collect()
}

/// Lê o arquivo do clover em que este app está (pelo `WAYLAND_DISPLAY`).
pub fn read_current() -> Vec<OutputInfo> {
    let Some(display) = std::env::var_os("WAYLAND_DISPLAY") else {
        return Vec::new();
    };
    let Some(path) = path_for(&display.to_string_lossy()) else {
        return Vec::new();
    };
    parse(&std::fs::read_to_string(path).unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let outputs = vec![OutputInfo {
            name: "eDP-1".into(),
            mode: "1920x1080@60".into(),
            scale: 1.25,
            position: (0, -1080),
            modes: vec!["1920x1080@60".into(), "1280x720@60".into()],
        }];
        let text = to_text(&outputs);
        assert_eq!(text, "eDP-1|1920x1080@60|1.25|0,-1080|1920x1080@60,1280x720@60\n");
        assert_eq!(parse(&text), outputs);
        assert!(parse("broken line\n").is_empty());
    }
}
