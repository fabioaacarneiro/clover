//! Desfazer (Edit → Undo, Ctrl+Z): cada ação que mexe em arquivos guarda o que fez,
//! e desfazer faz o contrário da última. Apagar de vez não se desfaz.
//!
//! - renomear → volta o nome antigo;
//! - mandar para a lixeira → restaura da lixeira;
//! - nova pasta → apaga a pasta (só se continuar vazia);
//! - copiar → manda as cópias para a lixeira (nada se perde se o usuário mexeu nelas);
//! - mover → leva de volta para a pasta de onde veio;
//! - atalhos e links criados → apaga os links (o original fica).

use std::path::{Path, PathBuf};

use crate::ops::{items_label, move_into};
use crate::trash;

/// Uma ação que dá para desfazer.
#[derive(Clone, Debug, PartialEq)]
pub enum UndoStep {
    Renamed {
        from: PathBuf,
        to: PathBuf,
    },
    /// Os nomes que os itens ganharam dentro da lixeira.
    Trashed(Vec<String>),
    CreatedFolder(PathBuf),
    /// (original, cópia) de cada item copiado.
    Copied(Vec<(PathBuf, PathBuf)>),
    /// (lugar antigo, lugar novo) de cada item movido.
    Moved(Vec<(PathBuf, PathBuf)>),
    Linked(Vec<PathBuf>),
}

impl UndoStep {
    /// O texto do menu ("Undo Rename"...).
    pub fn label(&self) -> &'static str {
        match self {
            UndoStep::Renamed { .. } => "Undo Rename",
            UndoStep::Trashed(_) => "Undo Delete",
            UndoStep::CreatedFolder(_) => "Undo New Folder",
            UndoStep::Copied(_) => "Undo Copy",
            UndoStep::Moved(_) => "Undo Move",
            UndoStep::Linked(_) => "Undo Paste Shortcut",
        }
    }
}

/// Desfaz uma ação. `trash_dir`: a pasta da lixeira. Devolve o aviso para a barra de
/// status, ou o erro.
pub fn undo(step: &UndoStep, trash_dir: &Path) -> Result<String, String> {
    match step {
        UndoStep::Renamed { from, to } => {
            if from.exists() {
                return Err(format!("{} already exists", from.display()));
            }
            std::fs::rename(to, from).map_err(|e| e.to_string())?;
            Ok("Rename undone".into())
        }
        UndoStep::Trashed(names) => {
            for name in names {
                trash::restore(trash_dir, name).map_err(|e| e.to_string())?;
            }
            Ok(format!("Restored {}", items_label(names.len())))
        }
        UndoStep::CreatedFolder(path) => {
            // `remove_dir` só apaga pasta vazia: o que o usuário pôs dentro não some.
            std::fs::remove_dir(path).map_err(|_| format!("{} is not empty", path.display()))?;
            Ok("New folder undone".into())
        }
        UndoStep::Copied(pairs) => {
            for (_, copy) in pairs {
                trash::move_to_trash(copy, trash_dir).map_err(|e| e.to_string())?;
            }
            Ok(format!("Moved the {} to the Trash", copies_label(pairs.len())))
        }
        UndoStep::Moved(pairs) => {
            for (old, new) in pairs {
                let folder = old.parent().ok_or("no folder to move back to")?;
                move_back(new, old, folder)?;
            }
            Ok(format!("Moved back {}", items_label(pairs.len())))
        }
        UndoStep::Linked(links) => {
            for link in links {
                std::fs::remove_file(link).map_err(|e| e.to_string())?;
            }
            Ok("Shortcut removed".into())
        }
    }
}

/// Leva `new` de volta para `folder`, com o nome antigo de `old` se ele estiver livre.
fn move_back(new: &Path, old: &Path, folder: &Path) -> Result<(), String> {
    if !old.exists() {
        return std::fs::rename(new, old)
            .or_else(|_| move_into(new, folder).map(|_| ()))
            .map_err(|e| e.to_string());
    }
    move_into(new, folder).map(|_| ()).map_err(|e| e.to_string())
}

fn copies_label(count: usize) -> String {
    if count == 1 {
        "copy".into()
    } else {
        format!("{count} copies")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desfaz_renomear_pasta_nova_e_links() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let trash_dir = d.join("Trash");
        std::fs::write(d.join("novo.txt"), "x").unwrap();
        let step = UndoStep::Renamed {
            from: d.join("velho.txt"),
            to: d.join("novo.txt"),
        };
        assert!(undo(&step, &trash_dir).is_ok());
        assert!(d.join("velho.txt").exists() && !d.join("novo.txt").exists());

        std::fs::create_dir(d.join("New folder")).unwrap();
        std::fs::write(d.join("New folder/coisa"), "").unwrap();
        // Com algo dentro, não apaga.
        assert!(undo(&UndoStep::CreatedFolder(d.join("New folder")), &trash_dir).is_err());
        std::fs::remove_file(d.join("New folder/coisa")).unwrap();
        assert!(undo(&UndoStep::CreatedFolder(d.join("New folder")), &trash_dir).is_ok());
        assert!(!d.join("New folder").exists());

        std::os::unix::fs::symlink(d.join("velho.txt"), d.join("atalho")).unwrap();
        assert!(undo(&UndoStep::Linked(vec![d.join("atalho")]), &trash_dir).is_ok());
        assert!(!d.join("atalho").exists() && d.join("velho.txt").exists());
    }

    #[test]
    fn desfaz_lixeira_copia_e_mover() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        let trash_dir = d.join("Trash");
        std::fs::write(d.join("a.txt"), "x").unwrap();
        let name = trash::move_to_trash(&d.join("a.txt"), &trash_dir).unwrap();
        assert!(undo(&UndoStep::Trashed(vec![name]), &trash_dir).is_ok());
        assert!(d.join("a.txt").exists());

        // Copiar: a cópia vai para a lixeira, o original fica.
        std::fs::create_dir(d.join("dest")).unwrap();
        std::fs::write(d.join("dest/a.txt"), "x").unwrap();
        let copied = UndoStep::Copied(vec![(d.join("a.txt"), d.join("dest/a.txt"))]);
        assert!(undo(&copied, &trash_dir).is_ok());
        assert!(!d.join("dest/a.txt").exists() && d.join("a.txt").exists());

        // Mover: volta para o lugar e o nome antigos.
        std::fs::rename(d.join("a.txt"), d.join("dest/a.txt")).unwrap();
        let moved = UndoStep::Moved(vec![(d.join("a.txt"), d.join("dest/a.txt"))]);
        assert!(undo(&moved, &trash_dir).is_ok());
        assert!(d.join("a.txt").exists() && !d.join("dest/a.txt").exists());
    }
}
