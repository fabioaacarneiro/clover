//! Arquivos na área de transferência: o formato que os gerenciadores de arquivos
//! trocam entre si ao copiar e colar (Nautilus, Dolphin, Thunar e o `clover-files`).
//!
//! - `x-special/gnome-copied-files`: a primeira linha diz `copy` ou `cut`, as outras são
//!   os endereços `file://` (o mais aceito, inclusive pelo Dolphin);
//! - `text/uri-list`: só os endereços, um por linha terminada em `\r\n` (padrão);
//! - `application/x-kde-cutselection`: `1` quando é recortar (o jeito do KDE).
//!
//! Tudo aqui é texto puro: montar e ler, sem Wayland (testável).

use std::path::{Path, PathBuf};

pub const GNOME_COPIED_FILES: &str = "x-special/gnome-copied-files";
pub const URI_LIST: &str = "text/uri-list";
pub const KDE_CUT: &str = "application/x-kde-cutselection";

/// Arquivos copiados (ou recortados: `cut`, eles saem do lugar ao colar).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileList {
    pub paths: Vec<PathBuf>,
    pub cut: bool,
}

impl FileList {
    /// A lista no formato `text/uri-list` (um `file://` por linha, com `\r\n`): o que
    /// vai nos arrastos entre apps.
    pub fn uri_list(&self) -> String {
        self.paths.iter().map(|p| format!("{}\r\n", to_uri(p))).collect()
    }

    /// Os formatos oferecidos aos outros apps e o conteúdo de cada um. O texto puro vai
    /// junto (colar num editor dá os caminhos).
    pub fn offers(&self) -> Vec<(String, Vec<u8>)> {
        let uris: Vec<String> = self.paths.iter().map(|p| to_uri(p)).collect();
        let action = if self.cut { "cut" } else { "copy" };
        let gnome = format!("{action}\n{}", uris.join("\n"));
        let uri_list = self.uri_list();
        let plain: Vec<String> = self.paths.iter().map(|p| p.display().to_string()).collect();
        let mut offers = vec![
            (GNOME_COPIED_FILES.to_string(), gnome.into_bytes()),
            (URI_LIST.to_string(), uri_list.into_bytes()),
            (
                "text/plain;charset=utf-8".to_string(),
                plain.join("\n").into_bytes(),
            ),
        ];
        if self.cut {
            offers.push((KDE_CUT.to_string(), b"1".to_vec()));
        }
        offers
    }

    /// Lê o conteúdo de um dos dois formatos de arquivos. `None` se não houver nenhum
    /// arquivo local (ex.: endereços da web).
    pub fn parse(mime: &str, text: &str) -> Option<FileList> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        let mut cut = false;
        if mime == GNOME_COPIED_FILES {
            cut = lines.next()? == "cut";
        }
        // No `text/uri-list`, linhas com `#` são comentários.
        let paths: Vec<PathBuf> = lines
            .filter(|l| !l.starts_with('#'))
            .filter_map(from_uri)
            .collect();
        if paths.is_empty() {
            return None;
        }
        Some(FileList { paths, cut })
    }
}

/// `/home/a b` → `file:///home/a%20b` (bytes fora do básico viram `%XX`; a `/` fica).
pub fn to_uri(path: &Path) -> String {
    let mut out = String::from("file://");
    for b in path.as_os_str().as_encoded_bytes() {
        let keep = b.is_ascii_alphanumeric() || b"/-_.~".contains(b);
        if keep {
            out.push(*b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `file:///home/a%20b` (ou `file://localhost/...`) → `/home/a b`. Outros esquemas: `None`.
pub fn from_uri(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = percent_decode(rest);
    Some(PathBuf::from(String::from_utf8_lossy(&bytes).into_owned()))
}

/// Troca cada `%XX` pelo byte dele.
fn percent_decode(text: &str) -> Vec<u8> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let hex = bytes.get(i + 1..i + 3).and_then(|h| std::str::from_utf8(h).ok());
        let value = hex.and_then(|h| u8::from_str_radix(h, 16).ok());
        match (bytes[i], value) {
            (b'%', Some(v)) => {
                out.push(v);
                i += 3;
            }
            (b, _) => {
                out.push(b);
                i += 1;
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ida_e_volta_com_espacos_e_acentos() {
        let path = PathBuf::from("/home/maria/Fotos de férias/a b.jpg");
        let uri = to_uri(&path);
        assert_eq!(uri, "file:///home/maria/Fotos%20de%20f%C3%A9rias/a%20b.jpg");
        assert_eq!(from_uri(&uri), Some(path));
        assert_eq!(from_uri("file://localhost/tmp/x"), Some(PathBuf::from("/tmp/x")));
        assert_eq!(from_uri("https://example.com/x"), None);
    }

    #[test]
    fn formato_do_gnome() {
        let list = FileList {
            paths: vec![PathBuf::from("/a"), PathBuf::from("/b c")],
            cut: true,
        };
        let offers = list.offers();
        let gnome = &offers.iter().find(|(m, _)| m == GNOME_COPIED_FILES).unwrap().1;
        assert_eq!(String::from_utf8_lossy(gnome), "cut\nfile:///a\nfile:///b%20c");
        assert!(offers.iter().any(|(m, _)| m == KDE_CUT));
        assert_eq!(
            FileList::parse(GNOME_COPIED_FILES, &String::from_utf8_lossy(gnome)),
            Some(list)
        );
    }

    #[test]
    fn uri_list_com_comentario() {
        let text = "# do Dolphin\r\nfile:///home/x.txt\r\nhttps://web\r\n";
        let list = FileList::parse(URI_LIST, text).unwrap();
        assert_eq!(list.paths, vec![PathBuf::from("/home/x.txt")]);
        assert!(!list.cut);
        assert_eq!(FileList::parse(URI_LIST, "https://web\r\n"), None);
    }
}
