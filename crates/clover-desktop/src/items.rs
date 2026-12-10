//! Os ícones da área de trabalho: a lixeira (Trash) e o que está na pasta Desktop do
//! usuário (sem os escondidos). Um atalho de app (`.desktop`) mostra o nome e o ícone
//! do app, não o nome do arquivo.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use clover_files::listing;

use crate::grid::SortKey;

/// A chave do Trash (os outros ícones usam o nome do arquivo, que nunca começa
/// com "::" na prática; o Trash não tem arquivo).
pub const TRASH_KEY: &str = "::trash";

/// O que o ícone é.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Trash {
        full: bool,
    },
    Folder,
    File {
        executable: bool,
    },
    /// Atalho de app: o ícone e o comando vêm do `.desktop`.
    App {
        icon: String,
        exec: String,
    },
}

/// Um ícone da área de trabalho.
#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// Nome do arquivo (ou `TRASH_KEY`): identifica o ícone na seleção e nas posições.
    pub key: String,
    /// O texto embaixo do ícone.
    pub label: String,
    /// O arquivo; no Trash, a pasta `Trash/files`.
    pub path: PathBuf,
    pub kind: Kind,
    pub size: u64,
    pub modified: Option<SystemTime>,
}

impl Item {
    pub fn is_trash(&self) -> bool {
        matches!(self.kind, Kind::Trash { .. })
    }

    /// Pode receber arquivos soltos em cima (pastas e o Trash).
    pub fn accepts_drop(&self) -> bool {
        matches!(self.kind, Kind::Trash { .. } | Kind::Folder)
    }

    /// O que a ordenação precisa.
    pub fn sort_key(&self) -> SortKey {
        let kind = self
            .key
            .rsplit_once('.')
            .map(|(_, ext)| ext.to_lowercase())
            .unwrap_or_default();
        SortKey {
            name: self.label.clone(),
            is_trash: self.is_trash(),
            is_dir: matches!(self.kind, Kind::Folder),
            size: self.size,
            kind,
            modified: self.modified,
        }
    }
}

/// A pasta Desktop do usuário: a de `XDG_DESKTOP_DIR` (no `user-dirs.dirs`), senão
/// `~/Desktop`, criada se não existir.
pub fn desktop_dir(home: &Path) -> PathBuf {
    let from_user_dirs = listing::user_dirs(home)
        .into_iter()
        .find(|(label, _)| label == "Desktop")
        .map(|(_, path)| path);
    let dir = from_user_dirs.unwrap_or_else(|| home.join("Desktop"));
    if !dir.is_dir() {
        let _ = std::fs::create_dir_all(&dir);
    }
    dir
}

/// A lixeira tem algo dentro.
pub fn trash_is_full(trash_files: &Path) -> bool {
    std::fs::read_dir(trash_files).is_ok_and(|mut list| list.next().is_some())
}

/// Os ícones da pasta `dir`, com o Trash primeiro se `show_trash`.
pub fn read_items(dir: &Path, show_trash: bool, trash_files: &Path) -> Vec<Item> {
    let mut out = Vec::new();
    if show_trash {
        out.push(Item {
            key: TRASH_KEY.into(),
            label: "Trash".into(),
            path: trash_files.to_path_buf(),
            kind: Kind::Trash {
                full: trash_is_full(trash_files),
            },
            size: 0,
            modified: None,
        });
    }
    let entries = listing::read_dir(dir, false).unwrap_or_default();
    for entry in entries {
        out.push(item_from_entry(entry));
    }
    out
}

fn item_from_entry(entry: listing::Entry) -> Item {
    let kind = if entry.is_dir {
        Kind::Folder
    } else {
        Kind::File {
            executable: entry.executable,
        }
    };
    let mut item = Item {
        key: entry.name.clone(),
        label: entry.name.clone(),
        path: entry.path,
        kind,
        size: entry.size,
        modified: entry.modified,
    };
    if entry.name.ends_with(".desktop") {
        app_shortcut(&mut item);
    }
    item
}

/// Um `.desktop`: o nome e o ícone do app (se o arquivo for um app de verdade).
fn app_shortcut(item: &mut Item) {
    let Ok(text) = std::fs::read_to_string(&item.path) else {
        return;
    };
    let id = item.key.trim_end_matches(".desktop");
    let entry = clover_apps::parse_desktop_entry(&text, id, &item.path);
    if entry.exec.is_empty() {
        return;
    }
    if !entry.name.is_empty() {
        item.label = entry.name;
    }
    item.kind = Kind::App {
        icon: entry.icon,
        exec: entry.exec,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pasta_com_arquivos_trash_primeiro_sem_escondidos() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = dir.path().join("Desktop");
        std::fs::create_dir_all(desktop.join("Projects")).unwrap();
        std::fs::write(desktop.join("notes.txt"), "hi").unwrap();
        std::fs::write(desktop.join(".hidden"), "").unwrap();
        let trash = dir.path().join("Trash/files");
        let items = read_items(&desktop, true, &trash);
        let keys: Vec<&str> = items.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys.len(), 3);
        assert_eq!(keys[0], TRASH_KEY);
        assert!(keys.contains(&"Projects") && keys.contains(&"notes.txt"));
        assert_eq!(items[0].kind, Kind::Trash { full: false });
        let without = read_items(&desktop, false, &trash);
        assert_eq!(without.len(), 2);
    }

    #[test]
    fn atalho_de_app_usa_o_nome_do_app() {
        let dir = tempfile::tempdir().unwrap();
        let text = "[Desktop Entry]\nType=Application\nName=Clover Terminal\nExec=clover-terminal\nIcon=utilities-terminal\n";
        std::fs::write(dir.path().join("term.desktop"), text).unwrap();
        let items = read_items(dir.path(), false, &dir.path().join("t"));
        assert_eq!(items[0].label, "Clover Terminal");
        assert_eq!(items[0].key, "term.desktop");
        assert_eq!(
            items[0].kind,
            Kind::App {
                icon: "utilities-terminal".into(),
                exec: "clover-terminal".into()
            }
        );
    }

    #[test]
    fn pasta_desktop_criada_se_faltar() {
        let dir = tempfile::tempdir().unwrap();
        let desktop = desktop_dir(dir.path());
        assert_eq!(desktop, dir.path().join("Desktop"));
        assert!(desktop.is_dir());
    }

    #[test]
    fn lixeira_cheia() {
        let dir = tempfile::tempdir().unwrap();
        assert!(!trash_is_full(dir.path()));
        std::fs::write(dir.path().join("x"), "").unwrap();
        assert!(trash_is_full(dir.path()));
    }
}
