//! A árvore de pastas (o painel "Folders" do Explorer++), sem desenho: quais pastas
//! estão abertas, as pastas de dentro de cada uma (lidas uma vez e guardadas) e a
//! lista de linhas para mostrar. O desenho fica em `folders_pane.rs`.
//!
//! As raízes são a pasta pessoal (Home), This PC (os discos) e a lixeira (Trash).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use crate::places;

/// Uma linha da árvore.
#[derive(Clone, Debug, PartialEq)]
pub struct TreeRow {
    pub path: PathBuf,
    pub label: String,
    /// Quantos níveis para dentro (0 = raiz).
    pub depth: usize,
    /// Mostra a setinha de abrir (pode ter pastas dentro).
    pub expandable: bool,
    pub expanded: bool,
}

/// Um item de primeiro nível ou um disco: o nome mostrado e o caminho.
#[derive(Clone, Debug, PartialEq)]
pub struct Root {
    pub label: String,
    pub path: PathBuf,
}

#[derive(Default)]
pub struct FolderTree {
    expanded: HashSet<PathBuf>,
    /// As pastas de dentro de cada pasta já aberta uma vez (nome, caminho).
    children: HashMap<PathBuf, Vec<Root>>,
}

impl FolderTree {
    #[cfg(test)]
    pub fn is_expanded(&self, path: &Path) -> bool {
        self.expanded.contains(path)
    }

    /// Abre a pasta fechada ou fecha a aberta.
    pub fn toggle(&mut self, path: &Path) {
        if !self.expanded.remove(path) {
            self.expanded.insert(path.to_path_buf());
        }
    }

    /// Abre as pastas do caminho até `location` (a árvore mostra onde se está).
    /// `roots`: as raízes que não são discos (Home, Trash).
    pub fn reveal(&mut self, location: &Path, roots: &[PathBuf], drives: &[Root]) {
        for path in ancestors_to_expand(location, roots, drives) {
            self.expanded.insert(path);
        }
    }

    /// Esquece as pastas lidas (F5, ou depois de criar/apagar/renomear pastas).
    pub fn forget(&mut self) {
        self.children.clear();
    }

    /// As linhas da árvore, de cima para baixo: cada raiz e, dentro das abertas, as
    /// pastas de dentro (lidas do disco na primeira vez). `drives` são os filhos de
    /// This PC.
    pub fn rows(&mut self, roots: &[Root], drives: &[Root], show_hidden: bool) -> Vec<TreeRow> {
        let mut rows = Vec::new();
        for root in roots {
            self.push_rows(root, 0, drives, show_hidden, &mut rows);
        }
        rows
    }

    /// Uma linha e, se ela estiver aberta, as de dentro (de novo, para cada uma).
    fn push_rows(
        &mut self,
        item: &Root,
        depth: usize,
        drives: &[Root],
        show_hidden: bool,
        rows: &mut Vec<TreeRow>,
    ) {
        let expanded = self.expanded.contains(&item.path);
        // Aberta: lê as de dentro antes (uma pasta aberta sem nada dentro perde a
        // setinha já nesta linha).
        let children = if expanded {
            self.children_of(&item.path, drives, show_hidden)
        } else {
            Vec::new()
        };
        // Pasta já lida uma vez sem nada dentro: sem setinha.
        let known_empty = self.children.get(&item.path).is_some_and(Vec::is_empty);
        rows.push(TreeRow {
            path: item.path.clone(),
            label: item.label.clone(),
            depth,
            expandable: !known_empty,
            expanded,
        });
        for child in &children {
            self.push_rows(child, depth + 1, drives, show_hidden, rows);
        }
    }

    /// As pastas de dentro (This PC: os discos), guardadas depois da primeira leitura.
    fn children_of(&mut self, path: &Path, drives: &[Root], show_hidden: bool) -> Vec<Root> {
        if places::is_virtual(path) {
            return drives.to_vec();
        }
        if let Some(known) = self.children.get(path) {
            return known.clone();
        }
        let found = read_subfolders(path, show_hidden);
        self.children.insert(path.to_path_buf(), found.clone());
        found
    }
}

/// As pastas dentro de `path`, em ordem alfabética sem diferenciar maiúsculas.
pub fn read_subfolders(path: &Path, show_hidden: bool) -> Vec<Root> {
    let Ok(items) = std::fs::read_dir(path) else {
        return Vec::new();
    };
    let mut folders = Vec::new();
    for item in items.flatten() {
        let name = item.file_name().to_string_lossy().to_string();
        if !show_hidden && name.starts_with('.') {
            continue;
        }
        // `metadata` segue links: um link para pasta também aparece.
        let is_dir = std::fs::metadata(item.path()).is_ok_and(|m| m.is_dir());
        if is_dir {
            folders.push(Root {
                label: name,
                path: item.path(),
            });
        }
    }
    folders.sort_by_key(|f| f.label.to_lowercase());
    folders
}

/// As pastas a abrir para `location` aparecer na árvore (sem ela mesma). Vale a raiz
/// mais funda que contém o lugar, entre `roots` (Home, Trash: ficam no primeiro
/// nível) e os discos (ficam dentro de This PC):
/// - dentro da pasta pessoal: Home e as do meio;
/// - na lixeira: nada (ela já está no primeiro nível);
/// - fora: This PC, o disco que contém o lugar e as do meio.
pub fn ancestors_to_expand(location: &Path, roots: &[PathBuf], drives: &[Root]) -> Vec<PathBuf> {
    if places::is_virtual(location) {
        return Vec::new();
    }
    // (caminho da raiz, é um disco)
    let mut best: Option<(&Path, bool)> = None;
    let candidates = roots.iter().map(|r| (r.as_path(), false));
    let drive_candidates = drives.iter().map(|d| (d.path.as_path(), true));
    for (path, is_drive) in candidates.chain(drive_candidates) {
        let deeper = best.is_none_or(|(b, _)| path.as_os_str().len() > b.as_os_str().len());
        if location.starts_with(path) && deeper {
            best = Some((path, is_drive));
        }
    }
    let Some((top, is_drive)) = best else {
        return Vec::new();
    };
    let mut open = Vec::new();
    if is_drive {
        open.push(places::this_pc());
    }
    if location == top {
        return open;
    }
    // De `top` até a pasta de cima do lugar (o próprio lugar não precisa abrir).
    let mut current = top.to_path_buf();
    open.push(current.clone());
    if let Ok(rest) = location.strip_prefix(top) {
        let parts: Vec<_> = rest.components().collect();
        for part in parts.iter().take(parts.len().saturating_sub(1)) {
            current = current.join(part);
            open.push(current.clone());
        }
    }
    open
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drives() -> Vec<Root> {
        vec![
            Root {
                label: places::ROOT_NAME.into(),
                path: PathBuf::from("/"),
            },
            Root {
                label: "Data".into(),
                path: PathBuf::from("/mnt/data"),
            },
        ]
    }

    #[test]
    fn o_que_abrir_para_mostrar_o_lugar() {
        let home = PathBuf::from("/home/ana");
        let trash = home.join(".local/share/Trash/files");
        let roots = [home.clone(), trash.clone()];
        let open = |path: &str| ancestors_to_expand(Path::new(path), &roots, &drives());
        assert_eq!(open("/home/ana/Music/Rock"), [home.clone(), home.join("Music")]);
        assert_eq!(open("/home/ana"), Vec::<PathBuf>::new());
        assert_eq!(
            open("/usr/share"),
            [places::this_pc(), PathBuf::from("/"), PathBuf::from("/usr")]
        );
        // O disco de caminho mais comprido ganha (/mnt/data, não /).
        assert_eq!(
            open("/mnt/data/fotos"),
            [places::this_pc(), PathBuf::from("/mnt/data")]
        );
        assert_eq!(open("/mnt/data"), [places::this_pc()]);
        assert!(ancestors_to_expand(&places::this_pc(), &roots, &drives()).is_empty());
        // A lixeira é raiz (mais funda que Home): nada a abrir; dentro dela, só ela.
        assert!(ancestors_to_expand(&trash, &roots, &drives()).is_empty());
        assert_eq!(
            ancestors_to_expand(&trash.join("velha/x"), &roots, &drives()),
            [trash.clone(), trash.join("velha")]
        );
    }

    #[test]
    fn linhas_com_pastas_de_verdade() {
        let dir = tempfile::tempdir().unwrap();
        let home = dir.path().to_path_buf();
        std::fs::create_dir_all(home.join("b-music/rock")).unwrap();
        std::fs::create_dir_all(home.join("A-docs")).unwrap();
        std::fs::create_dir_all(home.join(".hidden")).unwrap();
        std::fs::write(home.join("file.txt"), "x").unwrap();
        let roots = vec![
            Root {
                label: "Home".into(),
                path: home.clone(),
            },
            Root {
                label: "This PC".into(),
                path: places::this_pc(),
            },
        ];
        let mut tree = FolderTree::default();
        // Fechada: só as raízes.
        assert_eq!(tree.rows(&roots, &drives(), false).len(), 2);
        // Abre Home: as pastas (sem a oculta e sem o arquivo), em ordem.
        tree.toggle(&home);
        let rows = tree.rows(&roots, &drives(), false);
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(labels, ["Home", "A-docs", "b-music", "This PC"]);
        assert_eq!(rows[1].depth, 1);
        // A-docs aberta não tem nada dentro: perde a setinha.
        tree.toggle(&home.join("A-docs"));
        let rows = tree.rows(&roots, &drives(), false);
        assert!(!rows[1].expandable);
        // This PC aberto mostra os discos; mostrar ocultos (depois de esquecer o que
        // foi lido) traz a pasta oculta.
        tree.toggle(&places::this_pc());
        tree.forget();
        let rows = tree.rows(&roots, &drives(), true);
        let labels: Vec<&str> = rows.iter().map(|r| r.label.as_str()).collect();
        assert_eq!(
            labels,
            [
                "Home",
                ".hidden",
                "A-docs",
                "b-music",
                "This PC",
                places::ROOT_NAME,
                "Data"
            ]
        );
        // Mostrar o lugar abre o caminho até ele.
        let mut tree = FolderTree::default();
        tree.reveal(&home.join("b-music/rock"), std::slice::from_ref(&home), &drives());
        assert!(tree.is_expanded(&home) && tree.is_expanded(&home.join("b-music")));
    }
}
