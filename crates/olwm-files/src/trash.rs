//! Lixeira no padrão do freedesktop (a mesma dos outros gerenciadores de arquivos):
//! o arquivo vai para `~/.local/share/Trash/files/` e um `.trashinfo` em
//! `Trash/info/` guarda de onde veio e quando (para poder restaurar).

use std::path::{Path, PathBuf};

/// A pasta da lixeira do usuário.
pub fn trash_dir() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    data.join("Trash")
}

/// Caminho no formato da especificação: bytes especiais viram `%XX` (a `/` fica).
fn percent_encode(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        let keep = b.is_ascii_alphanumeric() || b"/-_.~".contains(&b);
        if keep {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Manda para a lixeira `trash` (a pasta da lixeira; normalmente `trash_dir()`).
pub fn move_to_trash(path: &Path, trash: &Path) -> std::io::Result<()> {
    let files = trash.join("files");
    let info = trash.join("info");
    std::fs::create_dir_all(&files)?;
    std::fs::create_dir_all(&info)?;
    let base = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| "item".into());
    // Nome livre na lixeira (o mesmo nome pode ser apagado várias vezes).
    let mut name = base.clone();
    let mut n = 2;
    while files.join(&name).exists() || info.join(format!("{name}.trashinfo")).exists() {
        name = format!("{base}.{n}");
        n += 1;
    }
    let absolute = std::fs::canonicalize(path)?;
    let date = chrono::Local::now().format("%Y-%m-%dT%H:%M:%S");
    let text = format!(
        "[Trash Info]\nPath={}\nDeletionDate={date}\n",
        percent_encode(&absolute.to_string_lossy())
    );
    std::fs::write(info.join(format!("{name}.trashinfo")), text)?;
    std::fs::rename(path, files.join(&name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trash_twice() {
        let dir = tempfile::tempdir().unwrap();
        let trash = dir.path().join("Trash");
        let file = dir.path().join("a b.txt");
        std::fs::write(&file, "1").unwrap();
        move_to_trash(&file, &trash).unwrap();
        assert!(!file.exists());
        assert!(trash.join("files/a b.txt").exists());
        let info = std::fs::read_to_string(trash.join("info/a b.txt.trashinfo")).unwrap();
        assert!(info.contains("a%20b.txt"), "{info}");
        assert!(info.contains("DeletionDate="));
        // Outro com o mesmo nome não sobrescreve.
        std::fs::write(&file, "2").unwrap();
        move_to_trash(&file, &trash).unwrap();
        assert!(trash.join("files/a b.txt.2").exists());
    }

    #[test]
    fn encoding() {
        assert_eq!(percent_encode("/home/a b/ção"), "/home/a%20b/%C3%A7%C3%A3o");
    }
}
