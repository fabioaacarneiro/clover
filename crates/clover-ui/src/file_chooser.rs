//! Seletor de arquivo dentro do app (escolher uma imagem, um arquivo...): as pastas e
//! os arquivos aceitos de uma pasta, "Up" para subir, duplo clique para entrar numa
//! pasta (ou escolher um arquivo), "Open" e "Cancel".
//!
//! Não abre outra janela: o app desenha o seletor no lugar da página, como um diálogo,
//! enquanto `show` não devolver uma resposta.
//!
//! ```ignore
//! if let Some(chooser) = &mut self.chooser {
//!     match chooser.show(ui) {
//!         Some(Choice::Picked(path)) => { usar(path); self.chooser = None; }
//!         Some(Choice::Cancelled) => self.chooser = None,
//!         None => {}
//!     }
//! }
//! ```

use std::path::{Path, PathBuf};

use clover_draw::file_icons::FileIcon;

use crate::ui::Ui;
use crate::widgets::TEXT;

/// Altura da lista.
const LIST_H: f32 = 320.0;
const LINE_H: f32 = 28.0;

/// A resposta do seletor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Choice {
    Picked(PathBuf),
    Cancelled,
}

/// Um item da pasta: o nome e se é pasta.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub is_dir: bool,
}

pub struct FileChooser {
    dir: PathBuf,
    /// Extensões aceitas, em minúsculas e sem o ponto (vazio = todas).
    extensions: Vec<String>,
    items: Vec<Item>,
    selected: Option<String>,
    error: Option<String>,
}

impl FileChooser {
    pub fn new(dir: PathBuf, extensions: &[&str]) -> FileChooser {
        let mut chooser = FileChooser {
            dir,
            extensions: extensions.iter().map(|e| e.to_lowercase()).collect(),
            items: Vec::new(),
            selected: None,
            error: None,
        };
        chooser.read();
        chooser
    }

    /// A pasta mostrada.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn read(&mut self) {
        self.selected = None;
        match list_dir(&self.dir, &self.extensions) {
            Ok(items) => {
                self.items = items;
                self.error = None;
            }
            Err(e) => {
                self.items.clear();
                self.error = Some(format!("Cannot open {}: {e}", self.dir.display()));
            }
        }
    }

    fn enter(&mut self, dir: PathBuf) {
        self.dir = dir;
        self.read();
    }

    /// Desenha o seletor. Devolve a resposta quando o usuário escolhe ou cancela.
    pub fn show(&mut self, ui: &mut Ui) -> Option<Choice> {
        let mut up = false;
        ui.row(|ui| {
            up = ui.button("Up").clicked;
            ui.label(&self.dir.display().to_string());
        });
        if up && let Some(parent) = self.dir.parent().map(Path::to_path_buf) {
            self.enter(parent);
        }
        if let Some(error) = &self.error {
            ui.label_dim(error);
        }
        let mut answer = None;
        let mut open_dir = None;
        let c = ui.theme().colors.clone();
        ui.scroll_area("file chooser", LIST_H, |ui| {
            for item in &self.items {
                let row = ui.allocate_tight(0.0, LINE_H);
                let id = ui.next_id(&item.name);
                let resp = ui.interact(id, row);
                let selected = self.selected.as_deref() == Some(item.name.as_str());
                if selected {
                    ui.fill(row, c.control_hover);
                } else if resp.hovered {
                    ui.fill(row, c.control);
                }
                let icon = if item.is_dir {
                    FileIcon::Folder
                } else {
                    FileIcon::File
                };
                ui.file_icon(icon, row.x + 8.0, row.y + 6.0, 16.0);
                ui.draw_text_in(&item.name, row, row.x + 32.0, TEXT, c.window_text);
                if resp.clicked {
                    self.selected = Some(item.name.clone());
                }
                if resp.double_clicked {
                    let path = self.dir.join(&item.name);
                    if item.is_dir {
                        open_dir = Some(path);
                    } else {
                        answer = Some(Choice::Picked(path));
                    }
                }
            }
        });
        if let Some(dir) = open_dir {
            self.enter(dir);
        }
        let chosen_file = self
            .selected
            .as_ref()
            .filter(|name| self.items.iter().any(|i| &i.name == *name && !i.is_dir))
            .map(|name| self.dir.join(name));
        ui.row(|ui| {
            if ui.accent_button("Open").clicked
                && let Some(path) = chosen_file
            {
                answer = Some(Choice::Picked(path));
            }
            if ui.button("Cancel").clicked {
                answer = Some(Choice::Cancelled);
            }
        });
        answer
    }
}

/// O arquivo tem uma das extensões (sem diferenciar maiúsculas; lista vazia = todas).
pub fn accepts(name: &str, extensions: &[String]) -> bool {
    if extensions.is_empty() {
        return true;
    }
    let Some((_, ext)) = name.rsplit_once('.') else {
        return false;
    };
    extensions.contains(&ext.to_lowercase())
}

/// As pastas (sem as ocultas) e os arquivos aceitos de `dir`: pastas primeiro, cada
/// grupo em ordem alfabética.
pub fn list_dir(dir: &Path, extensions: &[String]) -> std::io::Result<Vec<Item>> {
    let mut items = Vec::new();
    for entry in std::fs::read_dir(dir)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let is_dir = entry.path().is_dir();
        if is_dir || accepts(&name, extensions) {
            items.push(Item { name, is_dir });
        }
    }
    items.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extensoes() {
        let images = vec!["png".to_string(), "jpg".to_string()];
        assert!(accepts("Foto.JPG", &images));
        assert!(accepts("a.b.png", &images));
        assert!(!accepts("notes.txt", &images));
        assert!(!accepts("png", &images));
        assert!(accepts("qualquer", &[]));
    }

    #[test]
    fn lista_pastas_primeiro() {
        let dir = std::env::temp_dir().join(format!("clover-chooser-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Zeta")).unwrap();
        std::fs::create_dir_all(dir.join(".hidden")).unwrap();
        std::fs::write(dir.join("b.png"), "").unwrap();
        std::fs::write(dir.join("a.txt"), "").unwrap();
        std::fs::write(dir.join("A.png"), "").unwrap();
        let items = list_dir(&dir, &["png".to_string()]).unwrap();
        let names: Vec<&str> = items.iter().map(|i| i.name.as_str()).collect();
        assert_eq!(names, ["Zeta", "A.png", "b.png"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
