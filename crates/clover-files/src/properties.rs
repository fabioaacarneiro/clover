//! A caixa de propriedades (File → Properties, Alt+Enter, menu de contexto): nome,
//! tipo, lugar, tamanho (pastas: somado numa thread, com quantos arquivos e pastas),
//! datas, dono e grupo, e as permissões, que dá para mudar (Apply/OK). Com vários
//! itens: quantos e o tamanho somado.

use std::collections::HashMap;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::SystemTime;

use clover_ui::{Rect, Ui, Waker};

use crate::app::Explorer;
use crate::check_box::draw_check_box;
use crate::columns::format_date;
use crate::drives::short_size;
use crate::listing::{Entry, folder_entry, kind_label};
use crate::style::{DIM_TEXT, TEXT, TEXT_COLOR};
use crate::users::read_group_names;

const LINE_H: f32 = 22.0;
/// Onde começa o valor de cada linha (depois do rótulo).
const VALUE_X: f32 = 120.0;

/// Tamanho somado: bytes, arquivos e pastas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SizeCount {
    pub bytes: u64,
    pub files: u64,
    pub folders: u64,
}

/// Soma o tamanho de tudo em `paths` (pastas com tudo dentro; links não são seguidos).
pub fn measure(paths: &[PathBuf]) -> SizeCount {
    let mut total = SizeCount::default();
    for path in paths {
        add_tree(path, &mut total);
    }
    total
}

fn add_tree(path: &Path, total: &mut SizeCount) {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return;
    };
    if !meta.is_dir() {
        total.files += 1;
        total.bytes += meta.len();
        return;
    }
    total.folders += 1;
    let Ok(items) = std::fs::read_dir(path) else {
        return;
    };
    for item in items.flatten() {
        add_tree(&item.path(), total);
    }
}

/// `1234567` → `1,234,567`.
pub fn with_thousands(value: u64) -> String {
    let digits = value.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// "12.3 MB (12,345,678 bytes)".
pub fn size_text(bytes: u64) -> String {
    format!("{} ({} bytes)", short_size(bytes), with_thousands(bytes))
}

/// O que se mostra de um item só.
struct ItemInfo {
    entry: Entry,
    location: String,
    accessed: Option<SystemTime>,
    owner: String,
    group: String,
}

pub struct Properties {
    paths: Vec<PathBuf>,
    /// Um item só: os detalhes dele.
    item: Option<ItemInfo>,
    /// As permissões sendo editadas (um item só) e as que estão no disco.
    mode: u32,
    saved_mode: u32,
    /// O tamanho somado (chega da thread).
    size: Option<SizeCount>,
    size_result: mpsc::Receiver<SizeCount>,
    error: Option<String>,
}

impl Properties {
    pub fn new(paths: Vec<PathBuf>, owners: &HashMap<u32, String>, waker: Option<Waker>) -> Properties {
        let item = match paths.as_slice() {
            [single] => item_info(single, owners),
            _ => None,
        };
        let mode = item.as_ref().map(|i| i.entry.mode & 0o777).unwrap_or(0);
        // Somar uma pasta grande demora: numa thread, que acorda a janela no fim.
        let (sender, size_result) = mpsc::channel();
        let to_measure = paths.clone();
        std::thread::spawn(move || {
            let _ = sender.send(measure(&to_measure));
            if let Some(waker) = waker {
                waker.wake();
            }
        });
        Properties {
            paths,
            item,
            mode,
            saved_mode: mode,
            size: None,
            size_result,
            error: None,
        }
    }

    /// Grava as permissões mudadas.
    fn apply(&mut self) {
        if self.mode == self.saved_mode || self.item.is_none() {
            return;
        }
        let permissions = std::fs::Permissions::from_mode(self.mode);
        match std::fs::set_permissions(&self.paths[0], permissions) {
            Ok(()) => {
                self.saved_mode = self.mode;
                self.error = None;
            }
            Err(e) => self.error = Some(format!("Cannot change the permissions: {e}")),
        }
    }
}

/// Os detalhes de um item (nenhum se ele sumiu).
fn item_info(path: &Path, owners: &HashMap<u32, String>) -> Option<ItemInfo> {
    let meta = std::fs::metadata(path).ok()?;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "/".into());
    let entry = if meta.is_dir() {
        folder_entry(path, &name)?
    } else {
        Entry {
            name,
            path: path.to_path_buf(),
            size: meta.len(),
            modified: meta.modified().ok(),
            created: meta.created().ok(),
            mode: meta.permissions().mode(),
            uid: meta.uid(),
            executable: meta.permissions().mode() & 0o111 != 0,
            ..Entry::default()
        }
    };
    let groups = read_group_names();
    Some(ItemInfo {
        location: path.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        accessed: meta.accessed().ok(),
        owner: owners
            .get(&meta.uid())
            .cloned()
            .unwrap_or_else(|| meta.uid().to_string()),
        group: groups
            .get(&meta.gid())
            .cloned()
            .unwrap_or_else(|| meta.gid().to_string()),
        entry,
    })
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut properties) = explorer.properties.take() else {
        return;
    };
    if let Ok(size) = properties.size_result.try_recv() {
        properties.size = Some(size);
    }
    let title = match &properties.item {
        Some(item) => format!("{} Properties", item.entry.name),
        None => "Properties".to_string(),
    };
    let mut done = false;
    let mut cancelled = false;
    let close = ui.dialog(&title, 480.0, 470.0, |ui| {
        match &properties.item {
            Some(_) => single_item(ui, &mut properties),
            None => many_items(ui, &properties),
        }
        if let Some(error) = &properties.error {
            ui.label(error);
        }
        ui.space(8.0);
        ui.row(|ui| {
            if ui.accent_button("OK").clicked {
                properties.apply();
                done = properties.error.is_none();
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
            if ui.button("Apply").clicked {
                properties.apply();
            }
        });
    });
    if done {
        // As permissões aparecem na lista (coluna Permissions).
        explorer.reload();
    } else if !(close || cancelled) {
        explorer.properties = Some(properties);
    }
}

/// Um item: as linhas de informação e a grade das permissões.
fn single_item(ui: &mut Ui, properties: &mut Properties) {
    let Some(item) = &properties.item else {
        return;
    };
    let entry = &item.entry;
    let size = match properties.size {
        None => "Calculating…".to_string(),
        Some(size) if entry.is_dir => {
            format!(
                "{}, {} files, {} folders",
                size_text(size.bytes),
                size.files,
                size.folders.saturating_sub(1)
            )
        }
        Some(size) => size_text(size.bytes),
    };
    let lines = [
        ("Name:", entry.name.clone()),
        ("Type:", kind_label(entry)),
        ("Location:", item.location.clone()),
        ("Size:", size),
        ("Created:", entry.created.map(format_date).unwrap_or_default()),
        ("Modified:", entry.modified.map(format_date).unwrap_or_default()),
        ("Accessed:", item.accessed.map(format_date).unwrap_or_default()),
        ("Owner:", item.owner.clone()),
        ("Group:", item.group.clone()),
    ];
    for (label, value) in lines {
        info_line(ui, label, &value);
    }
    ui.space(10.0);
    permissions_grid(ui, &mut properties.mode);
}

/// Vários itens: quantos e o tamanho somado.
fn many_items(ui: &mut Ui, properties: &Properties) {
    let size = match properties.size {
        None => "Calculating…".to_string(),
        Some(size) => size_text(size.bytes),
    };
    let count = format!(
        "{} files, {} folders",
        files_in(properties),
        properties.paths.len() - files_in(properties)
    );
    info_line(ui, "Items:", &count);
    info_line(ui, "Size:", &size);
}

/// Quantos dos itens escolhidos são arquivos.
fn files_in(properties: &Properties) -> usize {
    properties.paths.iter().filter(|p| !p.is_dir()).count()
}

/// Uma linha "Rótulo:  valor".
fn info_line(ui: &mut Ui, label: &str, value: &str) {
    let row = ui.allocate_tight(0.0, LINE_H);
    ui.draw_text_in(label, row, row.x, TEXT, DIM_TEXT);
    let value_box = Rect::new(row.x, row.y, row.w, row.h);
    ui.draw_text_in(value, value_box, row.x + VALUE_X, TEXT, TEXT_COLOR);
}

/// A grade Read/Write/Execute × Owner/Group/Others: clicar num quadradinho liga ou
/// desliga a permissão (em `mode`; só vale depois do Apply/OK).
pub fn permissions_grid(ui: &mut Ui, mode: &mut u32) {
    let header = ui.allocate_tight(0.0, LINE_H);
    ui.draw_text_in("Permissions:", header, header.x, TEXT, DIM_TEXT);
    let titles = ["Read", "Write", "Execute"];
    for (column, title) in titles.iter().enumerate() {
        let x = header.x + VALUE_X + column as f32 * 80.0;
        ui.draw_text_in(title, header, x, TEXT, DIM_TEXT);
    }
    // Dono, grupo e outros: 3 bits cada (do mais alto para o mais baixo).
    for (who, shift) in [("Owner", 6), ("Group", 3), ("Others", 0)] {
        let row = ui.allocate_tight(0.0, LINE_H + 4.0);
        ui.draw_text_in(who, row, row.x + 12.0, TEXT, TEXT_COLOR);
        for (column, bit) in [0o4, 0o2, 0o1].into_iter().enumerate() {
            let mask = bit << shift;
            let x = row.x + VALUE_X + column as f32 * 80.0;
            let check_box = Rect::new(x, row.y + 4.0, 18.0, 18.0);
            if permission_box(ui, check_box, *mode & mask != 0) {
                *mode ^= mask;
            }
        }
    }
}

/// Um quadradinho de marcar. Devolve se foi clicado.
fn permission_box(ui: &mut Ui, rect: Rect, on: bool) -> bool {
    let id = ui.next_id("permission");
    let resp = ui.interact(id, rect);
    draw_check_box(ui, rect, on);
    resp.clicked
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soma_pastas_sem_seguir_links() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::write(d.join("a/x.txt"), "12345").unwrap();
        std::fs::write(d.join("a/b/y.txt"), "123").unwrap();
        std::os::unix::fs::symlink("/usr", d.join("a/link")).unwrap();
        let total = measure(&[d.join("a")]);
        // Dois arquivos de verdade e o link (conta como arquivo pequeno, sem entrar).
        assert_eq!(total.folders, 2);
        assert_eq!(total.files, 3);
        assert!(total.bytes >= 8 && total.bytes < 100);
    }

    #[test]
    fn numeros_com_milhar() {
        assert_eq!(with_thousands(0), "0");
        assert_eq!(with_thousands(999), "999");
        assert_eq!(with_thousands(1_234_567), "1,234,567");
        assert!(size_text(2048).ends_with("(2,048 bytes)"));
    }
}
