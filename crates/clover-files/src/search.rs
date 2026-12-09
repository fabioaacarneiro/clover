//! A busca (Tools → Search): anda pelas pastas a partir de uma, procurando nomes por
//! curinga e um atributo. Roda numa thread (`SearchRun`) para a janela não travar; o
//! botão Stop liga a bandeira `cancel`, que a busca olha a cada item.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc;

use clover_ui::Waker;

use crate::attributes::{Attribute, ItemFacts};
use crate::wildcard::matches_any;

/// O máximo de resultados (uma busca por "*" na pasta pessoal acharia tudo).
pub const MAX_RESULTS: usize = 5000;

/// O que procurar.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchQuery {
    pub folder: PathBuf,
    /// Padrões por curinga separados por `;` (vazio = qualquer nome).
    pub pattern: String,
    pub attribute: Attribute,
    pub subfolders: bool,
    pub case_sensitive: bool,
    /// Olhar também os itens ocultos (e entrar nas pastas ocultas).
    pub include_hidden: bool,
}

/// O fim de uma busca: o que achou e se parou antes (Stop ou limite).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SearchResult {
    pub found: Vec<PathBuf>,
    pub stopped: bool,
}

/// Procura (de cima para baixo, pasta por pasta). Os links para pastas não são
/// seguidos: um link que aponta para cima faria a busca andar em círculos.
pub fn search(query: &SearchQuery, cancel: &AtomicBool) -> SearchResult {
    let mut result = SearchResult::default();
    let mut folders = vec![query.folder.clone()];
    while let Some(folder) = folders.pop() {
        let Ok(items) = std::fs::read_dir(&folder) else {
            continue;
        };
        let mut paths: Vec<PathBuf> = items.flatten().map(|item| item.path()).collect();
        paths.sort();
        let mut inner_folders = Vec::new();
        for path in paths {
            if cancel.load(Ordering::Relaxed) || result.found.len() >= MAX_RESULTS {
                result.stopped = true;
                return result;
            }
            let Some(facts) = ItemFacts::of_path(&path) else {
                continue;
            };
            if facts.hidden && !query.include_hidden {
                continue;
            }
            if matches_query(query, &path, &facts) {
                result.found.push(path.clone());
            }
            if query.subfolders && facts.is_dir && !facts.is_link {
                inner_folders.push(path);
            }
        }
        // A pilha tira do fim: as pastas entram ao contrário para sair na ordem.
        inner_folders.reverse();
        folders.extend(inner_folders);
    }
    result
}

/// O item casa com o nome e o atributo procurados?
fn matches_query(query: &SearchQuery, path: &Path, facts: &ItemFacts) -> bool {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let name_ok = query.pattern.trim().is_empty() || matches_any(&query.pattern, &name, query.case_sensitive);
    name_ok && query.attribute.matches(facts)
}

/// Uma busca rodando numa thread.
pub struct SearchRun {
    cancel: Arc<AtomicBool>,
    result: mpsc::Receiver<SearchResult>,
}

impl SearchRun {
    /// Começa a busca; no fim, acorda a janela.
    pub fn start(query: SearchQuery, waker: Option<Waker>) -> SearchRun {
        let cancel = Arc::new(AtomicBool::new(false));
        let (sender, result) = mpsc::channel();
        let thread_cancel = cancel.clone();
        std::thread::spawn(move || {
            let _ = sender.send(search(&query, &thread_cancel));
            if let Some(waker) = waker {
                waker.wake();
            }
        });
        SearchRun { cancel, result }
    }

    /// Pede para parar (o que já achou chega mesmo assim).
    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// O resultado, se a busca já acabou.
    pub fn finished(&self) -> Option<SearchResult> {
        self.result.try_recv().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn query(folder: &Path, pattern: &str) -> SearchQuery {
        SearchQuery {
            folder: folder.to_path_buf(),
            pattern: pattern.to_string(),
            attribute: Attribute::Any,
            subfolders: true,
            case_sensitive: false,
            include_hidden: false,
        }
    }

    fn names(result: &SearchResult, base: &Path) -> Vec<String> {
        result
            .found
            .iter()
            .map(|p| p.strip_prefix(base).unwrap().display().to_string())
            .collect()
    }

    #[test]
    fn busca_por_nome_e_atributo() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("a/b")).unwrap();
        std::fs::create_dir_all(d.join(".hidden")).unwrap();
        std::fs::write(d.join("notes.txt"), "").unwrap();
        std::fs::write(d.join("a/b/deep.TXT"), "").unwrap();
        std::fs::write(d.join(".hidden/secret.txt"), "").unwrap();
        // Link para cima: não pode virar uma volta sem fim.
        std::os::unix::fs::symlink(d, d.join("a/loop")).unwrap();
        let never = AtomicBool::new(false);

        let found = search(&query(d, "*.txt"), &never);
        assert_eq!(names(&found, d), ["notes.txt", "a/b/deep.TXT"]);
        assert!(!found.stopped);

        let mut only_here = query(d, "*.txt");
        only_here.subfolders = false;
        assert_eq!(names(&search(&only_here, &never), d), ["notes.txt"]);

        let mut with_hidden = query(d, "*.txt");
        with_hidden.include_hidden = true;
        assert_eq!(search(&with_hidden, &never).found.len(), 3);

        let mut exact_case = query(d, "*.txt");
        exact_case.case_sensitive = true;
        assert_eq!(names(&search(&exact_case, &never), d), ["notes.txt"]);

        let mut links = query(d, "");
        links.attribute = Attribute::Link;
        assert_eq!(names(&search(&links, &never), d), ["a/loop"]);

        let mut folders = query(d, "");
        folders.attribute = Attribute::Folder;
        assert_eq!(names(&search(&folders, &never), d), ["a", "a/b", "a/loop"]);
    }

    #[test]
    fn parar_devolve_o_que_achou() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("x"), "").unwrap();
        let stop = AtomicBool::new(true);
        let result = search(&query(dir.path(), ""), &stop);
        assert!(result.stopped);
        assert!(result.found.is_empty());
    }
}
