//! Ler pastas e mostrar como o Explorador do Windows: pastas primeiro, nomes em
//! ordem alfabética, tamanho em KB, tipo pela extensão. Sem desenho: fácil de testar.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Um item de uma pasta.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: Option<SystemTime>,
    /// Quando foi criado (nem todo sistema de arquivos guarda).
    pub created: Option<SystemTime>,
    /// Arquivo com permissão de rodar (programa ou script).
    pub executable: bool,
    /// As permissões do Unix (`0o755`...) e o número do dono.
    pub mode: u32,
    pub uid: u32,
    /// É um link simbólico (o resto descreve para onde ele aponta).
    pub is_link: bool,
}

/// Os itens de uma pasta: pastas primeiro, depois arquivos, cada grupo em ordem
/// alfabética sem diferenciar maiúsculas. `show_hidden`: inclui os que começam com `.`.
pub fn read_dir(dir: &Path, show_hidden: bool) -> std::io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    for item in std::fs::read_dir(dir)? {
        let Ok(item) = item else { continue };
        let name = item.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        // `metadata` segue links: um link para pasta aparece como pasta.
        let meta = std::fs::metadata(item.path()).ok();
        let is_dir = meta.as_ref().is_some_and(|m| m.is_dir());
        let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let executable = meta
            .as_ref()
            .is_some_and(|m| !m.is_dir() && m.permissions().mode() & 0o111 != 0);
        let mode = meta.as_ref().map(|m| m.permissions().mode()).unwrap_or(0);
        let uid = meta.as_ref().map(|m| m.uid()).unwrap_or(0);
        let created = meta.as_ref().and_then(|m| m.created().ok());
        let modified = meta.and_then(|m| m.modified().ok());
        let is_link = item.file_type().is_ok_and(|t| t.is_symlink());
        entries.push(Entry {
            name,
            path: item.path(),
            is_dir,
            size,
            modified,
            created,
            executable,
            mode,
            uid,
            is_link,
        });
    }
    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(entries)
}

/// Uma pasta como item da lista, com o nome dado (para as telas This PC e Quick
/// access, que mostram pastas de lugares diferentes). `None` se ela não existir.
pub fn folder_entry(path: &Path, name: &str) -> Option<Entry> {
    let meta = std::fs::metadata(path).ok().filter(|m| m.is_dir())?;
    Some(Entry {
        name: name.to_string(),
        path: path.to_path_buf(),
        is_dir: true,
        modified: meta.modified().ok(),
        created: meta.created().ok(),
        mode: meta.permissions().mode(),
        uid: meta.uid(),
        ..Entry::default()
    })
}

/// Tamanho como no Explorador: sempre em KB arredondado para cima (1 byte = "1 KB");
/// a partir de 1 GB, com uma casa ("1.5 GB").
pub fn human_size(bytes: u64) -> String {
    const GB: u64 = 1024 * 1024 * 1024;
    if bytes >= GB {
        return format!("{:.1} GB", bytes as f64 / GB as f64);
    }
    let kb = bytes.div_ceil(1024);
    // Separador de milhar, como o Explorador mostra ("12,345 KB").
    let digits = kb.to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    format!("{out} KB")
}

/// O tipo mostrado na coluna "Type" (em inglês, regra 15).
pub fn kind_label(entry: &Entry) -> String {
    if entry.is_dir {
        return "File folder".into();
    }
    let ext = Path::new(&entry.name)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_lowercase);
    match ext.as_deref() {
        None => "File".into(),
        Some("txt") => "Text Document".into(),
        Some("desktop") => "Shortcut".into(),
        Some(ext) => format!("{} File", ext.to_uppercase()),
    }
}

/// Um nome que ainda não existe na pasta: `New folder`, `New folder (2)`...
pub fn unique_name(dir: &Path, base: &str) -> String {
    if !dir.join(base).exists() {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base} ({n})"))
        .find(|name| !dir.join(name).exists())
        .unwrap_or_else(|| base.to_string())
}

/// As pastas do usuário (Desktop, Documents...) pelo `~/.config/user-dirs.dirs` do
/// freedesktop; as que não estiverem lá usam `~/Nome`. Só as que existem.
pub fn user_dirs(home: &Path) -> Vec<(String, PathBuf)> {
    let config = std::fs::read_to_string(home.join(".config/user-dirs.dirs")).unwrap_or_default();
    let wanted = [
        ("Desktop", "XDG_DESKTOP_DIR"),
        ("Documents", "XDG_DOCUMENTS_DIR"),
        ("Downloads", "XDG_DOWNLOAD_DIR"),
        ("Music", "XDG_MUSIC_DIR"),
        ("Pictures", "XDG_PICTURES_DIR"),
        ("Videos", "XDG_VIDEOS_DIR"),
    ];
    let mut out = Vec::new();
    for (label, key) in wanted {
        let path = parse_user_dir(&config, key, home).unwrap_or_else(|| home.join(label));
        if path.is_dir() {
            out.push((label.to_string(), path));
        }
    }
    out
}

/// Lê uma linha `XDG_X_DIR="$HOME/Pasta"` do `user-dirs.dirs`.
fn parse_user_dir(config: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let line = config
        .lines()
        .find(|l| l.trim_start().starts_with(&format!("{key}=")))?;
    let value = line.split_once('=')?.1.trim().trim_matches('"');
    let path = value.replace("$HOME", &home.to_string_lossy());
    Some(PathBuf::from(path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sorting_and_hidden() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::create_dir(dir.path().join("zeta")).unwrap();
        std::fs::create_dir(dir.path().join("Alpha")).unwrap();
        std::fs::write(dir.path().join("b.txt"), "x").unwrap();
        std::fs::write(dir.path().join("A.png"), "x").unwrap();
        std::fs::write(dir.path().join(".hidden"), "x").unwrap();
        let names: Vec<String> = read_dir(dir.path(), false)
            .unwrap()
            .into_iter()
            .map(|e| e.name)
            .collect();
        assert_eq!(names, vec!["Alpha", "zeta", "A.png", "b.txt"]);
        assert_eq!(read_dir(dir.path(), true).unwrap().len(), 5);
    }

    #[test]
    fn sizes_and_kinds() {
        assert_eq!(human_size(0), "0 KB");
        assert_eq!(human_size(1), "1 KB");
        assert_eq!(human_size(1024), "1 KB");
        assert_eq!(human_size(1025), "2 KB");
        assert_eq!(human_size(12_345 * 1024), "12,345 KB");
        assert_eq!(human_size(3 * 1024 * 1024 * 1024 / 2), "1.5 GB");
        let e = |name: &str, is_dir| Entry {
            name: name.into(),
            path: name.into(),
            is_dir,
            ..Entry::default()
        };
        assert_eq!(kind_label(&e("x", true)), "File folder");
        assert_eq!(kind_label(&e("notes.txt", false)), "Text Document");
        assert_eq!(kind_label(&e("photo.JPG", false)), "JPG File");
        assert_eq!(kind_label(&e("Makefile", false)), "File");
    }

    #[test]
    fn names_and_user_dirs() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(unique_name(dir.path(), "New folder"), "New folder");
        std::fs::create_dir(dir.path().join("New folder")).unwrap();
        std::fs::create_dir(dir.path().join("New folder (2)")).unwrap();
        assert_eq!(unique_name(dir.path(), "New folder"), "New folder (3)");

        let home = dir.path();
        std::fs::create_dir_all(home.join(".config")).unwrap();
        std::fs::create_dir(home.join("Documentos")).unwrap();
        std::fs::create_dir(home.join("Downloads")).unwrap();
        std::fs::write(
            home.join(".config/user-dirs.dirs"),
            "XDG_DOCUMENTS_DIR=\"$HOME/Documentos\"\n",
        )
        .unwrap();
        let dirs = user_dirs(home);
        assert_eq!(
            dirs,
            vec![
                ("Documents".to_string(), home.join("Documentos")),
                ("Downloads".to_string(), home.join("Downloads"))
            ]
        );
    }
}
