//! Lixeira no padrão do freedesktop (a mesma dos outros gerenciadores de arquivos):
//! o arquivo vai para `~/.local/share/Trash/files/` e um `.trashinfo` em
//! `Trash/info/` guarda de onde veio e quando (para poder restaurar).
//!
//! Na pasta da lixeira o gerenciador mostra `Trash/files/`; restaurar lê o `.trashinfo`
//! do item e o devolve ao lugar; esvaziar apaga de vez as duas pastas.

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
/// Devolve o nome que o item ganhou lá dentro (para desfazer: `restore`).
pub fn move_to_trash(path: &Path, trash: &Path) -> std::io::Result<String> {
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
    let info_file = info.join(format!("{name}.trashinfo"));
    std::fs::write(&info_file, text)?;
    // Arquivo de outro disco (pendrive, outra partição): copia para a lixeira e apaga
    // o original. Se não deu, o `.trashinfo` sai também (não fica um item fantasma).
    if let Err(e) = crate::ops::rename_or_copy(path, &files.join(&name)) {
        let _ = std::fs::remove_file(&info_file);
        return Err(e);
    }
    Ok(name)
}

/// De onde veio o item `name` da lixeira (lido do `.trashinfo` dele).
pub fn original_path(trash: &Path, name: &str) -> Option<PathBuf> {
    let text = std::fs::read_to_string(trash.join("info").join(format!("{name}.trashinfo"))).ok()?;
    let encoded = text.lines().find_map(|line| line.strip_prefix("Path="))?;
    // O mesmo formato de um endereço `file://`.
    clover_ui::file_list::from_uri(&format!("file://{}", encoded.trim()))
}

/// Devolve o item `name` ao lugar de onde veio (recria a pasta, se ela sumiu). Não
/// passa por cima de um arquivo que já esteja lá.
pub fn restore(trash: &Path, name: &str) -> std::io::Result<PathBuf> {
    let Some(original) = original_path(trash, name) else {
        return Err(std::io::Error::other(format!(
            "{name}: original location unknown"
        )));
    };
    if original.exists() {
        let message = format!("{} already exists", original.display());
        return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, message));
    }
    if let Some(parent) = original.parent() {
        std::fs::create_dir_all(parent)?;
    }
    crate::ops::rename_or_copy(&trash.join("files").join(name), &original)?;
    let _ = std::fs::remove_file(trash.join("info").join(format!("{name}.trashinfo")));
    Ok(original)
}

/// Apaga de vez um item da lixeira (e o `.trashinfo` dele).
pub fn delete_forever(trash: &Path, name: &str) -> std::io::Result<()> {
    crate::ops::remove_tree(&trash.join("files").join(name))?;
    let _ = std::fs::remove_file(trash.join("info").join(format!("{name}.trashinfo")));
    Ok(())
}

/// Esvazia a lixeira: apaga de vez tudo o que está nela.
pub fn empty(trash: &Path) -> std::io::Result<()> {
    for folder in ["files", "info"] {
        let Ok(entries) = std::fs::read_dir(trash.join(folder)) else {
            continue;
        };
        for entry in entries {
            crate::ops::remove_tree(&entry?.path())?;
        }
    }
    Ok(())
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
    fn trash_from_another_disk() {
        // O arquivo num disco (`/dev/shm`) e a lixeira em outro (a pasta temporária):
        // o `rename` daria "Invalid cross-device link"; copia e apaga o original.
        let Ok(other_disk) = tempfile::tempdir_in("/dev/shm") else {
            return; // sem /dev/shm: não há como testar dois discos aqui
        };
        let home = tempfile::tempdir().unwrap();
        let trash = home.path().join("Trash");
        let folder = other_disk.path().join("pics");
        std::fs::create_dir(&folder).unwrap();
        std::fs::write(folder.join("a.txt"), "1").unwrap();
        let name = move_to_trash(&folder, &trash).unwrap();
        assert!(!folder.exists());
        assert!(trash.join("files/pics/a.txt").exists());
        // E volta para o disco de onde veio.
        let back = restore(&trash, &name).unwrap();
        assert_eq!(std::fs::read_to_string(back.join("a.txt")).unwrap(), "1");
        assert!(!trash.join("info/pics.trashinfo").exists());
    }

    #[test]
    fn failed_trash_leaves_no_info() {
        // Não deu para mover (o arquivo não existe mais): nenhum `.trashinfo` sobra.
        let dir = tempfile::tempdir().unwrap();
        let trash = dir.path().join("Trash");
        let gone = dir.path().join("gone.txt");
        std::fs::write(&gone, "x").unwrap();
        let link = dir.path().join("link");
        std::os::unix::fs::symlink(&gone, &link).unwrap();
        std::fs::remove_file(&gone).unwrap();
        assert!(move_to_trash(&link, &trash).is_err());
        let infos = std::fs::read_dir(trash.join("info")).unwrap().count();
        assert_eq!(infos, 0);
    }

    #[test]
    fn encoding() {
        assert_eq!(percent_encode("/home/a b/ção"), "/home/a%20b/%C3%A7%C3%A3o");
    }

    #[test]
    fn restaurar_e_esvaziar() {
        let dir = tempfile::tempdir().unwrap();
        let trash = dir.path().join("Trash");
        let folder = dir.path().join("Docs de 2026");
        std::fs::create_dir(&folder).unwrap();
        let file = folder.join("ata.txt");
        std::fs::write(&file, "1").unwrap();
        move_to_trash(&file, &trash).unwrap();
        assert_eq!(
            original_path(&trash, "ata.txt"),
            Some(std::fs::canonicalize(&folder).unwrap().join("ata.txt"))
        );

        // A pasta de origem sumiu: restaurar recria.
        std::fs::remove_dir(&folder).unwrap();
        restore(&trash, "ata.txt").unwrap();
        assert!(file.exists());
        assert!(!trash.join("files/ata.txt").exists());
        assert!(!trash.join("info/ata.txt.trashinfo").exists());

        // Já existe outro no lugar: não restaura.
        move_to_trash(&file, &trash).unwrap();
        std::fs::write(&file, "novo").unwrap();
        assert!(restore(&trash, "ata.txt").is_err());

        std::fs::create_dir(trash.join("files/pasta")).unwrap();
        empty(&trash).unwrap();
        assert_eq!(std::fs::read_dir(trash.join("files")).unwrap().count(), 0);
        assert_eq!(std::fs::read_dir(trash.join("info")).unwrap().count(), 0);
    }

    #[test]
    fn apagar_de_vez() {
        let dir = tempfile::tempdir().unwrap();
        let trash = dir.path().join("Trash");
        let file = dir.path().join("x");
        std::fs::write(&file, "1").unwrap();
        move_to_trash(&file, &trash).unwrap();
        delete_forever(&trash, "x").unwrap();
        assert!(!trash.join("files/x").exists());
        assert!(!trash.join("info/x.trashinfo").exists());
    }
}
