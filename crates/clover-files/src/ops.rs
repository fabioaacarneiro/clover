//! Copiar e mover arquivos e pastas (colar, arrastar).
//!
//! As funções daqui são simples e testadas; quem chama é o `Job`, que roda tudo numa
//! thread para a janela não travar copiando uma pasta grande.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

/// Nome livre para uma cópia em `dir`, como o Windows: `a.txt`, `a - Copy.txt`,
/// `a - Copy (2).txt`...
pub fn copy_name(dir: &Path, name: &str) -> String {
    free_name(dir, name, "Copy")
}

/// Nome livre para um atalho (link simbólico) ou link físico: `a - Shortcut.txt`...
pub fn link_name(dir: &Path, name: &str) -> String {
    free_name(dir, name, "Shortcut")
}

/// O nome se estiver livre; senão `nome - Palavra.ext`, `nome - Palavra (2).ext`...
fn free_name(dir: &Path, name: &str, word: &str) -> String {
    if !dir.join(name).exists() {
        return name.to_string();
    }
    let (stem, ext) = split_extension(name);
    let first = format!("{stem} - {word}{ext}");
    if !dir.join(&first).exists() {
        return first;
    }
    (2..)
        .map(|n| format!("{stem} - {word} ({n}){ext}"))
        .find(|candidate| !dir.join(candidate).exists())
        .unwrap_or(first)
}

/// Cria em `dest_dir` um atalho (link simbólico) para `source` ("Paste Shortcut").
/// Devolve o caminho do atalho.
pub fn make_symlink(source: &Path, dest_dir: &Path) -> io::Result<PathBuf> {
    let target = dest_dir.join(link_name(dest_dir, &file_name(source)));
    std::os::unix::fs::symlink(source, &target)?;
    Ok(target)
}

/// Cria em `dest_dir` um link físico para o arquivo `source` ("Paste Hard Link"; só
/// arquivos, no mesmo disco). Devolve o caminho novo.
pub fn make_hard_link(source: &Path, dest_dir: &Path) -> io::Result<PathBuf> {
    if source.is_dir() {
        let name = file_name(source);
        return Err(io::Error::other(format!(
            "{name} is a folder (hard links are for files)"
        )));
    }
    let target = dest_dir.join(link_name(dest_dir, &file_name(source)));
    std::fs::hard_link(source, &target)?;
    Ok(target)
}

/// O nome do arquivo de um caminho, como texto.
fn file_name(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// `foto.jpg` → (`foto`, `.jpg`); `.bashrc` e `pasta` ficam sem extensão.
fn split_extension(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(dot) if dot > 0 => (&name[..dot], &name[dot..]),
        _ => (name, ""),
    }
}

/// Não deixa pôr uma pasta dentro dela mesma (ou de uma subpasta dela).
fn check_not_inside(source: &Path, dest_dir: &Path) -> io::Result<()> {
    if dest_dir.starts_with(source) {
        let name = source.file_name().unwrap_or_default().to_string_lossy();
        return Err(io::Error::other(format!("cannot put {name} inside itself")));
    }
    Ok(())
}

/// Copia `source` (arquivo, pasta inteira ou atalho) para dentro de `dest_dir`.
/// Devolve o caminho da cópia.
pub fn copy_into(source: &Path, dest_dir: &Path) -> io::Result<PathBuf> {
    check_not_inside(source, dest_dir)?;
    let name = source
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let target = dest_dir.join(copy_name(dest_dir, &name));
    copy_tree(source, &target)?;
    Ok(target)
}

/// Copia um item para `target` (que ainda não existe); pastas, com tudo dentro.
fn copy_tree(source: &Path, target: &Path) -> io::Result<()> {
    let kind = std::fs::symlink_metadata(source)?.file_type();
    if kind.is_symlink() {
        // O atalho continua apontando para o mesmo lugar.
        let points_to = std::fs::read_link(source)?;
        return std::os::unix::fs::symlink(points_to, target);
    }
    if kind.is_dir() {
        std::fs::create_dir(target)?;
        for entry in std::fs::read_dir(source)? {
            let entry = entry?;
            copy_tree(&entry.path(), &target.join(entry.file_name()))?;
        }
        return Ok(());
    }
    std::fs::copy(source, target).map(|_| ())
}

/// Move `source` para dentro de `dest_dir`. No mesmo disco é só trocar de lugar;
/// entre discos, copia e apaga o original.
pub fn move_into(source: &Path, dest_dir: &Path) -> io::Result<PathBuf> {
    check_not_inside(source, dest_dir)?;
    let name = source
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    // Mover para a mesma pasta não faz nada.
    if source.parent() == Some(dest_dir) {
        return Ok(source.to_path_buf());
    }
    let target = dest_dir.join(copy_name(dest_dir, &name));
    match std::fs::rename(source, &target) {
        Ok(()) => Ok(target),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_tree(source, &target)?;
            remove_tree(source)?;
            Ok(target)
        }
        Err(e) => Err(e),
    }
}

/// Troca `from` de lugar para `to` (o caminho final). No mesmo disco é só renomear;
/// entre discos (um pendrive, outra partição) o `rename` falha, então copia e apaga o
/// original.
pub fn rename_or_copy(from: &Path, to: &Path) -> io::Result<()> {
    match std::fs::rename(from, to) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_tree(from, to)?;
            remove_tree(from)
        }
        Err(e) => Err(e),
    }
}

/// Apaga de vez (sem lixeira): arquivo, atalho ou pasta inteira.
pub fn remove_tree(path: &Path) -> io::Result<()> {
    let kind = std::fs::symlink_metadata(path)?.file_type();
    if kind.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    }
}

/// O que um trabalho fez: cada item que deu certo (de onde veio, onde ficou) e o
/// primeiro erro, se parou no meio.
#[derive(Clone, Debug, PartialEq)]
pub struct JobResult {
    pub done: Vec<(PathBuf, PathBuf)>,
    pub error: Option<String>,
    /// Era mover (não copiar).
    pub moved: bool,
}

/// Um colar (ou arrastar) em andamento numa thread.
pub struct Job {
    /// Para mostrar enquanto roda: "Copying 3 items…".
    pub label: String,
    done: mpsc::Receiver<JobResult>,
}

impl Job {
    /// Começa a copiar (`cut = false`) ou mover os `sources` para `dest_dir`. `wake`
    /// acorda a janela quando terminar.
    pub fn start(
        sources: Vec<PathBuf>,
        dest_dir: PathBuf,
        cut: bool,
        wake: impl Fn() + Send + 'static,
    ) -> Job {
        let verb = if cut { "Moving" } else { "Copying" };
        let label = format!("{verb} {}…", items_label(sources.len()));
        let (sender, done) = mpsc::channel();
        std::thread::spawn(move || {
            let result = run(&sources, &dest_dir, cut);
            let _ = sender.send(result);
            wake();
        });
        Job { label, done }
    }

    /// `Some` quando terminou.
    pub fn finished(&self) -> Option<JobResult> {
        self.done.try_recv().ok()
    }
}

/// Faz o trabalho: para no primeiro erro (como o Windows, que pergunta).
fn run(sources: &[PathBuf], dest_dir: &Path, cut: bool) -> JobResult {
    let mut result = JobResult {
        done: Vec::new(),
        error: None,
        moved: cut,
    };
    for source in sources {
        let outcome = if cut {
            move_into(source, dest_dir)
        } else {
            copy_into(source, dest_dir)
        };
        match outcome {
            // Mover para a mesma pasta não muda nada: não conta.
            Ok(target) if target == *source => {}
            Ok(target) => result.done.push((source.clone(), target)),
            Err(e) => {
                let name = file_name(source);
                result.error = Some(format!("{name}: {e}"));
                break;
            }
        }
    }
    result
}

/// "1 item", "3 items".
pub fn items_label(count: usize) -> String {
    if count == 1 {
        "1 item".into()
    } else {
        format!("{count} items")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nomes_de_copia() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        assert_eq!(copy_name(d, "a.txt"), "a.txt");
        std::fs::write(d.join("a.txt"), "").unwrap();
        assert_eq!(copy_name(d, "a.txt"), "a - Copy.txt");
        std::fs::write(d.join("a - Copy.txt"), "").unwrap();
        assert_eq!(copy_name(d, "a.txt"), "a - Copy (2).txt");
        std::fs::create_dir(d.join(".config")).unwrap();
        assert_eq!(copy_name(d, ".config"), ".config - Copy");
    }

    #[test]
    fn copia_pasta_inteira_e_na_mesma_pasta() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        std::fs::create_dir_all(src.join("sub")).unwrap();
        std::fs::write(src.join("sub/x.txt"), "oi").unwrap();
        std::os::unix::fs::symlink("sub/x.txt", src.join("link")).unwrap();
        let dest = dir.path().join("dest");
        std::fs::create_dir(&dest).unwrap();

        let copied = copy_into(&src, &dest).unwrap();
        assert_eq!(std::fs::read_to_string(copied.join("sub/x.txt")).unwrap(), "oi");
        assert_eq!(
            std::fs::read_link(copied.join("link")).unwrap(),
            PathBuf::from("sub/x.txt")
        );
        assert!(src.exists());

        // Colar na mesma pasta faz "src - Copy".
        let again = copy_into(&src, dir.path()).unwrap();
        assert_eq!(again.file_name().unwrap(), "src - Copy");
    }

    #[test]
    fn move_e_nao_entra_em_si_mesma() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        std::fs::create_dir_all(a.join("inner")).unwrap();
        assert!(move_into(&a, &a.join("inner")).is_err());
        assert!(copy_into(&a, &a).is_err());

        let file = dir.path().join("f.txt");
        std::fs::write(&file, "1").unwrap();
        let moved = move_into(&file, &a).unwrap();
        assert!(!file.exists());
        assert_eq!(moved, a.join("f.txt"));
        // Mover para onde já está não muda nada.
        assert_eq!(move_into(&moved, &a).unwrap(), moved);
    }

    #[test]
    fn atalhos_e_links() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join("a.txt"), "x").unwrap();
        std::fs::create_dir(d.join("pasta")).unwrap();
        let dest = d.join("dest");
        std::fs::create_dir(&dest).unwrap();
        let link = make_symlink(&d.join("a.txt"), &dest).unwrap();
        assert_eq!(link, dest.join("a.txt"));
        assert_eq!(std::fs::read_link(&link).unwrap(), d.join("a.txt"));
        // O nome já existe: "- Shortcut".
        let second = make_symlink(&d.join("a.txt"), &dest).unwrap();
        assert_eq!(second, dest.join("a - Shortcut.txt"));
        let hard = make_hard_link(&d.join("a.txt"), &dest).unwrap();
        assert_eq!(hard, dest.join("a - Shortcut (2).txt"));
        assert_eq!(std::fs::read_to_string(hard).unwrap(), "x");
        // Pasta não tem link físico.
        assert!(make_hard_link(&d.join("pasta"), &dest).is_err());
    }

    #[test]
    fn trabalho_em_segundo_plano() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("f.txt");
        std::fs::write(&file, "1").unwrap();
        let dest = dir.path().join("d");
        std::fs::create_dir(&dest).unwrap();
        let job = Job::start(vec![file.clone()], dest.clone(), false, || {});
        assert_eq!(job.label, "Copying 1 item…");
        let result = loop {
            if let Some(r) = job.finished() {
                break r;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        };
        assert_eq!(result.done, vec![(file.clone(), dest.join("f.txt"))]);
        assert_eq!(result.error, None);
        assert!(dest.join("f.txt").exists() && file.exists());
    }
}
