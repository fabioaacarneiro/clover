//! A caixa "Set Permissions and Dates" (File → Set Permissions and Dates..., como o
//! "Set File Attributes" do Explorer++): muda as permissões e as datas de
//! modificação e de acesso de todos os itens escolhidos de uma vez. Só o que foi
//! mexido na caixa muda: uma permissão que não foi clicada fica como está em cada
//! item, e uma data que não foi editada também. (A data de criação o Linux não deixa
//! mudar.)

use std::fs::{File, FileTimes};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use chrono::{Local, NaiveDateTime, TimeZone};
use clover_ui::Ui;

use crate::app::Explorer;
use crate::ops::items_label;
use crate::properties::permissions_grid;

/// O formato das datas na caixa.
const DATE_FORMAT: &str = "%Y-%m-%d %H:%M:%S";

/// As permissões novas de um item: os bits de `changed` vêm de `wanted`, o resto
/// fica como em `old` (inclusive os bits especiais, como o setuid).
pub fn merge_mode(old: u32, wanted: u32, changed: u32) -> u32 {
    (old & !changed) | (wanted & changed)
}

/// `"2026-12-09 10:30:00"` (ou sem os segundos), na hora local → o instante.
pub fn parse_date_time(text: &str) -> Option<SystemTime> {
    let text = text.trim();
    let naive = NaiveDateTime::parse_from_str(text, DATE_FORMAT)
        .or_else(|_| NaiveDateTime::parse_from_str(text, "%Y-%m-%d %H:%M"))
        .ok()?;
    let local = Local.from_local_datetime(&naive).earliest()?;
    Some(SystemTime::from(local))
}

/// O instante como texto da caixa.
pub fn date_time_text(time: SystemTime) -> String {
    let local: chrono::DateTime<Local> = time.into();
    local.format(DATE_FORMAT).to_string()
}

pub struct PermissionsDialog {
    paths: Vec<PathBuf>,
    /// As permissões na caixa e as do primeiro item (o que mudou é a diferença).
    mode: u32,
    first_mode: u32,
    modified: String,
    first_modified: String,
    accessed: String,
    first_accessed: String,
    error: Option<String>,
}

impl PermissionsDialog {
    /// A caixa começa com as permissões e as datas do primeiro item.
    pub fn new(paths: Vec<PathBuf>) -> Option<PermissionsDialog> {
        let meta = std::fs::metadata(paths.first()?).ok()?;
        let mode = meta.permissions().mode() & 0o777;
        let modified = meta.modified().map(date_time_text).unwrap_or_default();
        let accessed = meta.accessed().map(date_time_text).unwrap_or_default();
        Some(PermissionsDialog {
            paths,
            mode,
            first_mode: mode,
            first_modified: modified.clone(),
            modified,
            first_accessed: accessed.clone(),
            accessed,
            error: None,
        })
    }

    /// Aplica o que mudou em todos os itens. Devolve o primeiro erro.
    fn apply(&self) -> Result<(), String> {
        let modified = self.changed_date(&self.modified, &self.first_modified, "modified")?;
        let accessed = self.changed_date(&self.accessed, &self.first_accessed, "accessed")?;
        let changed = self.mode ^ self.first_mode;
        for path in &self.paths {
            apply_to(path, self.mode, changed, modified, accessed).map_err(|e| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                format!("{name}: {e}")
            })?;
        }
        Ok(())
    }

    /// A data nova, se o texto mudou (erro se não der para ler).
    fn changed_date(&self, text: &str, first: &str, what: &str) -> Result<Option<SystemTime>, String> {
        if text.trim() == first.trim() {
            return Ok(None);
        }
        match parse_date_time(text) {
            Some(time) => Ok(Some(time)),
            None => Err(format!("The {what} date must look like 2026-12-09 10:30:00")),
        }
    }
}

/// Muda um item: permissões (os bits de `changed`) e as datas dadas.
fn apply_to(
    path: &Path,
    mode: u32,
    changed: u32,
    modified: Option<SystemTime>,
    accessed: Option<SystemTime>,
) -> std::io::Result<()> {
    if changed != 0 {
        let old = std::fs::metadata(path)?.permissions().mode() & 0o7777;
        let new = merge_mode(old, mode, changed);
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(new))?;
    }
    if modified.is_none() && accessed.is_none() {
        return Ok(());
    }
    let mut times = FileTimes::new();
    if let Some(time) = modified {
        times = times.set_modified(time);
    }
    if let Some(time) = accessed {
        times = times.set_accessed(time);
    }
    // Abrir só para leitura basta para mudar as datas (também abre pastas).
    File::open(path)?.set_times(times)
}

impl Explorer {
    /// File → Set Permissions and Dates... com os itens escolhidos.
    pub fn open_permissions_dialog(&mut self) {
        let paths = self.tab().selected_paths();
        if paths.is_empty() || self.in_virtual() {
            return;
        }
        self.permissions_dialog = PermissionsDialog::new(paths);
    }
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.permissions_dialog.take() else {
        return;
    };
    let mut done = false;
    let mut cancelled = false;
    let close = ui.dialog("Set Permissions and Dates", 500.0, 340.0, |ui| {
        let what = match dialog.paths.as_slice() {
            [single] => single
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            many => items_label(many.len()),
        };
        ui.label(&format!("Change: {what}"));
        permissions_grid(ui, &mut dialog.mode);
        ui.space(6.0);
        ui.label("Date modified:");
        ui.text_input("date-modified", &mut dialog.modified, "2026-12-09 10:30:00");
        ui.label("Date accessed:");
        ui.text_input("date-accessed", &mut dialog.accessed, "2026-12-09 10:30:00");
        if let Some(error) = &dialog.error {
            ui.label(error);
        }
        ui.row(|ui| {
            if ui.accent_button("OK").clicked {
                match dialog.apply() {
                    Ok(()) => done = true,
                    Err(e) => dialog.error = Some(e),
                }
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if done {
        explorer.message = Some(format!("Changed {}", items_label(dialog.paths.len())));
        explorer.reload();
    }
    if done || cancelled || close {
        ui.clear_focus();
    } else {
        explorer.permissions_dialog = Some(dialog);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_os_bits_mexidos_mudam() {
        // Ligou o "rodar" do dono: o resto de cada arquivo fica.
        assert_eq!(merge_mode(0o644, 0o744, 0o100), 0o744);
        assert_eq!(merge_mode(0o600, 0o744, 0o100), 0o700);
        // O setuid (fora da grade) fica.
        assert_eq!(merge_mode(0o4755, 0o700, 0o055), 0o4700);
        assert_eq!(merge_mode(0o640, 0o000, 0), 0o640);
    }

    #[test]
    fn datas_vao_e_voltam() {
        let time = parse_date_time("2024-02-29 13:45:10").unwrap();
        assert_eq!(date_time_text(time), "2024-02-29 13:45:10");
        let without_seconds = parse_date_time(" 2024-02-29 13:45 ").unwrap();
        assert_eq!(date_time_text(without_seconds), "2024-02-29 13:45:00");
        assert_eq!(parse_date_time("29/02/2024"), None);
    }

    #[test]
    fn aplica_em_varios_itens() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::write(&a, "").unwrap();
        std::fs::write(&b, "").unwrap();
        std::fs::set_permissions(&a, std::fs::Permissions::from_mode(0o644)).unwrap();
        std::fs::set_permissions(&b, std::fs::Permissions::from_mode(0o600)).unwrap();
        let mut dialog = PermissionsDialog::new(vec![a.clone(), b.clone()]).unwrap();
        dialog.mode |= 0o100;
        dialog.modified = "2020-01-02 03:04:05".into();
        dialog.apply().unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&a), 0o744);
        assert_eq!(mode(&b), 0o700);
        let modified = std::fs::metadata(&b).unwrap().modified().unwrap();
        assert_eq!(date_time_text(modified), "2020-01-02 03:04:05");
        // Data escrita errado: erro, nada some.
        dialog.accessed = "ontem".into();
        assert!(dialog.apply().is_err());
    }
}
