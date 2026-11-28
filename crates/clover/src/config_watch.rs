//! Recarrega a configuração sozinho quando o `config.lua` ou o `settings.lua` (das
//! Configurações) muda (subetapa 1.5).
//!
//! Jeito simples de propósito: uma vez por segundo olha a data de modificação e o
//! tamanho dos dois arquivos (um `stat` cada, custo desprezível). Mudou → `reload_config`.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use smithay::reexports::calloop::{
    EventLoop,
    timer::{TimeoutAction, Timer},
};

use crate::backend::CalloopData;

/// O que muda quando o arquivo é salvo. `None` = o arquivo não existe.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

pub fn init(event_loop: &mut EventLoop<CalloopData>, path: Option<PathBuf>) {
    let Some(path) = path else { return };
    let settings = clover_config::settings::settings_path(&path);
    let both = move || (stamp(&path), stamp(&settings));
    let mut last = both();
    let timer = Timer::from_duration(Duration::from_secs(1));
    let result = event_loop.handle().insert_source(timer, move |_, _, data| {
        let now = both();
        if now != last {
            last = now;
            tracing::info!("configuration files changed");
            data.state.reload_config();
        }
        TimeoutAction::ToDuration(Duration::from_secs(1))
    });
    if let Err(e) = result {
        tracing::warn!("config watcher: {e}");
    }
}
