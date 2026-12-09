//! Os favoritos (Bookmarks, como no Explorer++): pastas guardadas com um nome, que
//! aparecem no menu Bookmarks e na barra de favoritos.
//!
//! Ficam num arquivo de texto em `~/.local/share/clover/files-bookmarks` (um favorito
//! por linha: `nome<TAB>caminho`). São dados do usuário, escritos pelo programa: por
//! isso não vão no `config.lua` (decisão D15), e sim na pasta de dados
//! (`XDG_DATA_HOME`), que é a que se leva num backup.

use std::path::{Path, PathBuf};

/// Um favorito: o nome mostrado e a pasta.
#[derive(Clone, Debug, PartialEq)]
pub struct Bookmark {
    pub name: String,
    pub path: PathBuf,
}

/// Um arquivo do clover na pasta de dados do usuário (`XDG_DATA_HOME`, ou
/// `~/.local/share`). Também usado pelos botões de programas.
pub fn data_file(name: &str) -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/share")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    data.join("clover").join(name)
}

/// O arquivo dos favoritos.
pub fn bookmarks_file() -> PathBuf {
    data_file("files-bookmarks")
}

/// Lê os favoritos (nenhum se o arquivo não existe).
pub fn load(path: &Path) -> Vec<Bookmark> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    parse(&text)
}

/// Grava os favoritos (cria a pasta se precisar).
pub fn save(path: &Path, bookmarks: &[Bookmark]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, to_text(bookmarks))
}

/// O texto do arquivo: uma linha por favorito.
pub fn to_text(bookmarks: &[Bookmark]) -> String {
    let mut text = String::new();
    for bookmark in bookmarks {
        text.push_str(&clean(&bookmark.name));
        text.push('\t');
        text.push_str(&clean(&bookmark.path.to_string_lossy()));
        text.push('\n');
    }
    text
}

/// Lê o texto; linhas sem caminho são puladas.
pub fn parse(text: &str) -> Vec<Bookmark> {
    let mut bookmarks = Vec::new();
    for line in text.lines() {
        let Some((name, path)) = line.split_once('\t') else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        bookmarks.push(Bookmark {
            name: name.to_string(),
            path: PathBuf::from(path),
        });
    }
    bookmarks
}

/// Tira TAB e quebra de linha (estragariam o arquivo).
pub fn clean(text: &str) -> String {
    text.replace(['\t', '\n'], " ")
}

/// Já existe um favorito para esta pasta.
pub fn has_path(bookmarks: &[Bookmark], path: &Path) -> bool {
    bookmarks.iter().any(|b| b.path == path)
}

/// "Bookmark All Tabs": acrescenta as pastas que ainda não são favoritos (cada uma
/// uma vez só). Devolve quantas entraram.
pub fn add_missing(bookmarks: &mut Vec<Bookmark>, new: Vec<Bookmark>) -> usize {
    let mut added = 0;
    for bookmark in new {
        if !has_path(bookmarks, &bookmark.path) {
            bookmarks.push(bookmark);
            added += 1;
        }
    }
    added
}

/// O lugar do vizinho de `index` numa lista de `len` itens: o de antes (`up`) ou o
/// de depois, sem sair da lista. Para os botões "Move Up"/"Move Down".
pub fn neighbor(index: usize, len: usize, up: bool) -> usize {
    if up {
        index.saturating_sub(1)
    } else {
        (index + 1).min(len.saturating_sub(1))
    }
}

/// O número no fim de um comando (`"bookmark.go.3"` com o começo `"bookmark.go."`
/// dá 3).
pub fn command_index(id: &str, prefix: &str) -> Option<usize> {
    id.strip_prefix(prefix)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bookmark(name: &str, path: &str) -> Bookmark {
        Bookmark {
            name: name.into(),
            path: PathBuf::from(path),
        }
    }

    #[test]
    fn vai_e_volta() {
        let list = vec![
            bookmark("Projetos", "/home/ana/Projetos"),
            bookmark("Fotos de 2026", "/home/ana/Fotos de 2026"),
        ];
        assert_eq!(parse(&to_text(&list)), list);
    }

    #[test]
    fn linhas_estragadas_sao_puladas_e_tab_no_nome_nao_estraga() {
        let list = parse("lixo\nsem caminho\t\nBom\t/x\n");
        assert_eq!(list, vec![bookmark("Bom", "/x")]);
        let text = to_text(&[bookmark("a\tb", "/y")]);
        assert_eq!(parse(&text), vec![bookmark("a b", "/y")]);
    }

    #[test]
    fn todas_as_abas_sem_repetir() {
        let mut list = vec![bookmark("Home", "/home/ana")];
        let tabs = vec![
            bookmark("Home", "/home/ana"),
            bookmark("Docs", "/home/ana/Docs"),
            bookmark("Docs de novo", "/home/ana/Docs"),
        ];
        assert_eq!(add_missing(&mut list, tabs), 1);
        assert_eq!(list.len(), 2);
        assert_eq!(list[1].name, "Docs");
    }

    #[test]
    fn vizinho_nao_sai_da_lista() {
        assert_eq!(neighbor(0, 3, true), 0);
        assert_eq!(neighbor(1, 3, true), 0);
        assert_eq!(neighbor(1, 3, false), 2);
        assert_eq!(neighbor(2, 3, false), 2);
        assert_eq!(neighbor(0, 0, false), 0);
    }

    #[test]
    fn numero_do_comando() {
        assert_eq!(command_index("bookmark.go.3", "bookmark.go."), Some(3));
        assert_eq!(command_index("bookmark.go.x", "bookmark.go."), None);
        assert_eq!(command_index("program.run.0", "bookmark.go."), None);
    }

    #[test]
    fn grava_e_le_o_arquivo() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clover/files-bookmarks");
        let list = vec![bookmark("Home", "/home/ana")];
        save(&path, &list).unwrap();
        assert_eq!(load(&path), list);
        assert!(load(&dir.path().join("nada")).is_empty());
    }
}
