//! Desenha o ícone de um item (pasta, disco, arquivo) ou de um lugar: o do tema de
//! ícones quando existe (Win11-dark, D20), senão a pasta e a folha desenhadas por
//! código.

use std::path::Path;

use clover_draw::file_icons::FileIcon;
use clover_ui::Ui;

use crate::app::Explorer;
use crate::kinds;
use crate::listing::Entry;

/// O ícone de um item da lista com o canto em `(x, y)` e `size` pontos.
pub fn draw_entry_icon(explorer: &mut Explorer, ui: &mut Ui, entry: &Entry, x: f32, y: f32, size: f32) {
    let names = if entry.is_dir {
        icon_names_for_place(explorer, &entry.path)
    } else {
        kinds::file_icons(&entry.name, entry.executable)
    };
    let fallback = if entry.is_dir {
        FileIcon::Folder
    } else {
        FileIcon::File
    };
    draw_named(explorer, ui, &names, fallback, x, y, size);
}

/// O ícone de um lugar (árvore, abas, barra de endereço).
pub fn draw_place_icon(explorer: &mut Explorer, ui: &mut Ui, path: &Path, x: f32, y: f32, size: f32) {
    let names = icon_names_for_place(explorer, path);
    draw_named(explorer, ui, &names, FileIcon::Folder, x, y, size);
}

/// Os nomes de ícone de uma pasta: discos (inclusive This PC), lixeira, pasta
/// pessoal e as do usuário têm o seu.
fn icon_names_for_place(explorer: &Explorer, path: &Path) -> Vec<&'static str> {
    if crate::places::is_virtual(path) {
        return vec!["computer", "drive-harddisk", "folder"];
    }
    if let Some(drive) = explorer.drives.at(path)
        && drive.path == path
    {
        return kinds::drive_icons(drive.kind, path);
    }
    kinds::folder_icons(path, &explorer.home, &explorer.trash_files(), explorer.trash_full)
}

/// O primeiro ícone do tema da lista `names`; sem nenhum, o desenhado por código.
pub fn draw_named(
    explorer: &mut Explorer,
    ui: &mut Ui,
    names: &[&str],
    fallback: FileIcon,
    x: f32,
    y: f32,
    size: f32,
) {
    let px = (size as f64 * ui.scale()).round() as u32;
    match explorer.icons.get(names, px) {
        Some(image) => {
            let image = image.clone();
            ui.draw_image(&image, x, y);
        }
        None => ui.file_icon(fallback, x, y, size),
    }
}
