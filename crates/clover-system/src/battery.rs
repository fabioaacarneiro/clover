//! Bateria pelos arquivos do kernel em `/sys/class/power_supply/BAT*/`: a
//! porcentagem (`capacity`), o estado (`status`) e, quando o kernel informa, a energia
//! que sobra e o consumo agora (para o tempo restante do painel da bateria).

use std::path::Path;

/// O que a bateria está fazendo (o arquivo `status`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Charge {
    Discharging,
    Charging,
    Full,
    /// Na tomada, mas sem carregar (alguns notebooks param antes dos 100%).
    NotCharging,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    /// Na tomada (carregando ou já cheia).
    pub plugged: bool,
    pub charge: Charge,
    /// Minutos até acabar (só descarregando e quando o kernel dá energia e consumo).
    pub minutes_left: Option<u32>,
}

/// O estado pelo texto do arquivo `status`.
pub fn parse_charge(status: &str) -> Charge {
    match status.trim() {
        "Charging" => Charge::Charging,
        "Full" => Charge::Full,
        "Not charging" => Charge::NotCharging,
        _ => Charge::Discharging,
    }
}

/// Minutos até acabar, pela energia que sobra e o consumo agora (as duas na mesma
/// unidade: µWh e µW, ou µAh e µA). Sem consumo, não dá para saber.
pub fn minutes_left(remaining: u64, rate: u64) -> Option<u32> {
    if rate == 0 {
        return None;
    }
    Some((remaining * 60 / rate) as u32)
}

/// A frase do painel da bateria: "2 h 30 min remaining", "Charging", "Fully
/// charged"... `None` quando não há o que dizer além da porcentagem.
pub fn battery_status_text(battery: &Battery) -> Option<String> {
    match battery.charge {
        Charge::Charging => Some("Charging".into()),
        Charge::Full => Some("Fully charged".into()),
        Charge::NotCharging => Some("Plugged in".into()),
        Charge::Discharging => battery.minutes_left.map(time_text),
    }
}

/// "2 h 30 min remaining", "45 min remaining", "3 h remaining".
fn time_text(minutes: u32) -> String {
    let (hours, rest) = (minutes / 60, minutes % 60);
    let time = match (hours, rest) {
        (0, m) => format!("{m} min"),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    };
    format!("{time} remaining")
}

/// Um número de um arquivo da bateria (`None` se faltar ou não for número).
fn read_number(dir: &Path, name: &str) -> Option<u64> {
    std::fs::read_to_string(dir.join(name)).ok()?.trim().parse().ok()
}

/// A primeira bateria em `root` (normalmente `/sys/class/power_supply`).
pub fn read(root: &Path) -> Option<Battery> {
    if crate::fake() {
        // `CLOVER_FAKE_BATTERY=0`: o teste de um computador de mesa, sem bateria.
        if std::env::var("CLOVER_FAKE_BATTERY").as_deref() == Ok("0") {
            return None;
        }
        return Some(Battery {
            percent: 76,
            plugged: false,
            charge: Charge::Discharging,
            minutes_left: Some(150),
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
    let percent = read_number(&dir, "capacity")?.min(100) as u8;
    let status = std::fs::read_to_string(dir.join("status")).unwrap_or_default();
    let charge = parse_charge(&status);
    // Uns kernels dão energia (µWh e µW), outros carga (µAh e µA).
    let energy = read_number(&dir, "energy_now").zip(read_number(&dir, "power_now"));
    let charge_pair = read_number(&dir, "charge_now").zip(read_number(&dir, "current_now"));
    let minutes = match (charge, energy.or(charge_pair)) {
        (Charge::Discharging, Some((remaining, rate))) => minutes_left(remaining, rate),
        _ => None,
    };
    Some(Battery {
        percent,
        plugged: charge != Charge::Discharging,
        charge,
        minutes_left: minutes,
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
        let battery = read(dir.path()).unwrap();
        assert_eq!((battery.percent, battery.plugged), (57, true));
        assert_eq!(battery_status_text(&battery).as_deref(), Some("Charging"));
        std::fs::write(dir.path().join("BAT1/status"), "Discharging\n").unwrap();
        assert!(!read(dir.path()).unwrap().plugged);
    }

    #[test]
    fn tempo_restante() {
        let dir = tempfile::tempdir().unwrap();
        let bat = dir.path().join("BAT0");
        std::fs::create_dir(&bat).unwrap();
        std::fs::write(bat.join("capacity"), "40").unwrap();
        std::fs::write(bat.join("status"), "Discharging").unwrap();
        // 30 Wh restantes e 12 W de consumo: 2 h 30 min.
        std::fs::write(bat.join("energy_now"), "30000000").unwrap();
        std::fs::write(bat.join("power_now"), "12000000").unwrap();
        let battery = read(dir.path()).unwrap();
        assert_eq!(battery.minutes_left, Some(150));
        assert_eq!(
            battery_status_text(&battery).as_deref(),
            Some("2 h 30 min remaining")
        );
        // Cheia na tomada.
        std::fs::write(bat.join("status"), "Full").unwrap();
        let battery = read(dir.path()).unwrap();
        assert_eq!(battery.minutes_left, None);
        assert_eq!(battery_status_text(&battery).as_deref(), Some("Fully charged"));
    }

    #[test]
    fn contas_e_frases() {
        assert_eq!(minutes_left(30, 0), None);
        assert_eq!(minutes_left(3_000_000, 4_000_000), Some(45));
        assert_eq!(time_text(45), "45 min remaining");
        assert_eq!(time_text(180), "3 h remaining");
        // Descarregando sem saber o consumo: só a porcentagem.
        let battery = Battery {
            percent: 50,
            plugged: false,
            charge: Charge::Discharging,
            minutes_left: None,
        };
        assert_eq!(battery_status_text(&battery), None);
    }
}
