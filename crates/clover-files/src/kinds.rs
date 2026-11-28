//! Qual ícone do tema mostrar para cada item (nomes do freedesktop.org: `folder`,
//! `folder-documents`, `image-x-generic`...). Uma lista do mais específico ao mais
//! genérico: o primeiro que o tema tiver é o usado.
//!
//! O tipo vem da extensão (uma tabela pequena com os tipos comuns), sem ler o
//! conteúdo do arquivo: simples e rápido para pastas grandes.

use std::path::Path;

use crate::drives::DriveKind;

/// Os nomes de ícone de uma pasta. `home` e `trash` deixam a pasta pessoal e a lixeira
/// com o ícone delas; as pastas do usuário (Documents...) também têm o seu.
pub fn folder_icons(path: &Path, home: &Path, trash: &Path, trash_full: bool) -> Vec<&'static str> {
    if path == trash {
        let name = if trash_full {
            "user-trash-full"
        } else {
            "user-trash"
        };
        return vec![name, "user-trash", "folder"];
    }
    if path == home {
        return vec!["user-home", "folder"];
    }
    if path == Path::new("/") {
        return vec!["drive-harddisk", "folder"];
    }
    let special = match path.file_name().and_then(|n| n.to_str()) {
        Some("Desktop") => Some("user-desktop"),
        Some("Documents") => Some("folder-documents"),
        Some("Downloads") => Some("folder-download"),
        Some("Music") => Some("folder-music"),
        Some("Pictures") => Some("folder-pictures"),
        Some("Videos") => Some("folder-videos"),
        Some("Templates") => Some("folder-templates"),
        Some("Public") => Some("folder-publicshare"),
        _ => None,
    };
    // As pastas especiais só quando estão direto na pasta pessoal.
    match special {
        Some(name) if path.parent() == Some(home) => vec![name, "folder"],
        _ => vec!["folder"],
    }
}

/// Os nomes de ícone de um disco: o do sistema, um pendrive ou uma pasta de rede.
pub fn drive_icons(kind: DriveKind, path: &Path) -> Vec<&'static str> {
    match kind {
        DriveKind::Local if path == Path::new("/") => {
            vec!["drive-harddisk-system", "drive-harddisk", "folder"]
        }
        DriveKind::Local => vec!["drive-harddisk", "folder"],
        DriveKind::Removable => vec!["drive-removable-media", "drive-harddisk", "folder"],
        DriveKind::Network => vec!["network-server", "folder-remote", "folder"],
    }
}

/// Os nomes de ícone de um arquivo, pela extensão. `executable`: tem permissão de
/// rodar (programas e scripts sem extensão conhecida).
pub fn file_icons(name: &str, executable: bool) -> Vec<&'static str> {
    let ext = name
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    let specific: &[&'static str] = match ext.as_str() {
        "txt" | "log" | "md" | "conf" | "ini" | "cfg" => &["text-x-generic"],
        "pdf" => &["application-pdf"],
        "png" | "jpg" | "jpeg" | "gif" | "bmp" | "webp" | "svg" | "tif" | "tiff" | "ico" => {
            &["image-x-generic"]
        }
        "mp3" | "ogg" | "flac" | "wav" | "m4a" | "opus" | "aac" => &["audio-x-generic"],
        "mp4" | "mkv" | "webm" | "avi" | "mov" | "wmv" => &["video-x-generic"],
        "zip" | "tar" | "gz" | "xz" | "bz2" | "zst" | "7z" | "rar" | "tgz" => &["package-x-generic"],
        "deb" => &["application-x-deb", "package-x-generic"],
        "rpm" => &["application-x-rpm", "package-x-generic"],
        "sh" | "bash" | "zsh" | "fish" | "py" | "pl" | "rb" | "lua" => &["text-x-script"],
        "rs" | "c" | "h" | "cpp" | "hpp" | "go" | "java" | "js" | "ts" | "toml" | "yaml" | "yml" | "json"
        | "xml" => &["text-x-script", "text-x-generic"],
        "html" | "htm" => &["text-html", "text-x-generic"],
        "doc" | "docx" | "odt" | "rtf" => &["x-office-document", "text-x-generic"],
        "xls" | "xlsx" | "ods" | "csv" => &["x-office-spreadsheet", "text-x-generic"],
        "ppt" | "pptx" | "odp" => &["x-office-presentation", "text-x-generic"],
        "iso" | "img" => &["application-x-cd-image", "media-optical", "package-x-generic"],
        "appimage" => &["application-x-executable"],
        _ if executable => &["application-x-executable"],
        _ => &[],
    };
    let mut names = specific.to_vec();
    // Último recurso: um arquivo qualquer.
    for generic in ["text-x-generic", "unknown"] {
        if !names.contains(&generic) {
            names.push(generic);
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn pastas_especiais() {
        let home = PathBuf::from("/home/maria");
        let trash = PathBuf::from("/home/maria/.local/share/Trash/files");
        assert_eq!(folder_icons(&home, &home, &trash, false)[0], "user-home");
        assert_eq!(
            folder_icons(&home.join("Documents"), &home, &trash, false)[0],
            "folder-documents"
        );
        // "Documents" dentro de outra pasta é uma pasta comum.
        assert_eq!(
            folder_icons(&home.join("x/Documents"), &home, &trash, false),
            ["folder"]
        );
        assert_eq!(folder_icons(&trash, &home, &trash, true)[0], "user-trash-full");
        assert_eq!(
            folder_icons(Path::new("/"), &home, &trash, false)[0],
            "drive-harddisk"
        );
    }

    #[test]
    fn arquivos_pela_extensao() {
        assert_eq!(file_icons("Foto.JPG", false)[0], "image-x-generic");
        assert_eq!(file_icons("a.tar.gz", false)[0], "package-x-generic");
        assert_eq!(file_icons("main.rs", false)[0], "text-x-script");
        assert_eq!(file_icons("programa", true)[0], "application-x-executable");
        assert_eq!(file_icons("sem-extensao", false), ["text-x-generic", "unknown"]);
        assert_eq!(*file_icons("x.deb", false).last().unwrap(), "unknown");
    }
}
