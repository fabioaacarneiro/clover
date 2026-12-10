//! Energia: suspender o computador e saber se ele está na bateria.

use std::path::Path;

use crate::{battery, run};

/// Suspende pelo `systemctl suspend` (o logind confere a permissão). No modo de teste
/// só anota `systemctl suspend` em `~/system.log`: um teste nunca suspende a máquina.
pub fn suspend() -> bool {
    run("systemctl", &["suspend"])
}

/// A bateria está descarregando (o computador está fora da tomada). Sem bateria,
/// conta como na tomada.
pub fn on_battery() -> bool {
    let root = Path::new("/sys/class/power_supply");
    battery::read(root).is_some_and(|b| !b.plugged)
}
