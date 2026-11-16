//! Bateria pelos arquivos do kernel em `/sys/class/power_supply/BAT*/`.

use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    /// Na tomada (carregando ou já cheia).
    pub plugged: bool,
}

/// A primeira bateria em `root` (normalmente `/sys/class/power_supply`).
pub fn read(root: &Path) -> Option<Battery> {
    if crate::fake() {
        return Some(Battery {
            percent: 76,
            plugged: false,
        });
    }
    let mut dirs: Vec<_> = std::fs::read_dir(root)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    dirs.sort();
    let dir = dirs.into_iter().find(|d| {
        d.file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with("BAT"))
    })?;
    let percent = std::fs::read_to_string(dir.join("capacity"))
        .ok()?
        .trim()
        .parse::<u8>()
        .ok()?;
    let status = std::fs::read_to_string(dir.join("status")).unwrap_or_default();
    let plugged = matches!(status.trim(), "Charging" | "Full" | "Not charging");
    Some(Battery {
        percent: percent.min(100),
        plugged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reading() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(read(dir.path()), None);
        std::fs::create_dir(dir.path().join("AC")).unwrap();
        std::fs::create_dir(dir.path().join("BAT1")).unwrap();
        std::fs::write(dir.path().join("BAT1/capacity"), "57\n").unwrap();
        std::fs::write(dir.path().join("BAT1/status"), "Charging\n").unwrap();
        assert_eq!(
            read(dir.path()),
            Some(Battery {
                percent: 57,
                plugged: true
            })
        );
        std::fs::write(dir.path().join("BAT1/status"), "Discharging\n").unwrap();
        assert!(!read(dir.path()).unwrap().plugged);
    }
}
