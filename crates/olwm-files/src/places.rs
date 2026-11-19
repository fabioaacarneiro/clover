//! Os lugares "de mentira" do Explorador: **This PC** (as pastas do usuário e os
//! discos) e **Quick access** (as pastas fixadas). Não são pastas de verdade; ficam
//! guardados como caminhos especiais que nenhuma pasta real tem (não começam com `/`),
//! assim o resto do código (histórico, abas) trata todos os lugares do mesmo jeito.
//!
//! Também: o `~` das pastas fixadas, o "subir" (↑) e as partes da barra de endereço.
//! Tudo puro (só contas com caminhos), com testes.

use std::path::{Path, PathBuf};

const THIS_PC: &str = "::this-pc";
const QUICK_ACCESS: &str = "::quick-access";

/// O nome do disco do sistema (`/`), igual na tela This PC e na barra de endereço.
pub const ROOT_NAME: &str = "Local Disk (/)";

pub fn this_pc() -> PathBuf {
    PathBuf::from(THIS_PC)
}

pub fn quick_access() -> PathBuf {
    PathBuf::from(QUICK_ACCESS)
}

/// É This PC ou Quick access (não dá para criar, colar nem apagar ali).
pub fn is_virtual(path: &Path) -> bool {
    path == Path::new(THIS_PC) || path == Path::new(QUICK_ACCESS)
}

/// `~` e `~/pasta` viram caminhos de verdade.
pub fn expand_home(text: &str, home: &Path) -> PathBuf {
    if text == "~" {
        return home.to_path_buf();
    }
    match text.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(text),
    }
}

/// O contrário: dentro da pasta pessoal, o caminho começa com `~` (fica igual se
/// a pasta pessoal mudar de lugar).
pub fn contract_home(path: &Path, home: &Path) -> String {
    match path.strip_prefix(home) {
        Ok(rest) if rest.as_os_str().is_empty() => "~".to_string(),
        Ok(rest) => format!("~/{}", rest.display()),
        Err(_) => path.display().to_string(),
    }
}

/// Onde a janela abre (opção `files.start`).
pub fn start_place(start: &str, home: &Path) -> PathBuf {
    match start {
        "home" => home.to_path_buf(),
        "quick_access" => quick_access(),
        _ => this_pc(),
    }
}

/// O que foi digitado na barra de endereço (aceita "This PC", "Quick access" e `~`).
pub fn typed_place(text: &str, home: &Path) -> PathBuf {
    let text = text.trim();
    match text.to_lowercase().as_str() {
        "this pc" => this_pc(),
        "quick access" => quick_access(),
        _ => expand_home(text, home),
    }
}

/// O "subir" (↑): da pasta pessoal e do disco do sistema sobe para This PC (como no
/// Windows); dos lugares de mentira não sobe.
pub fn parent(path: &Path, home: &Path) -> Option<PathBuf> {
    if is_virtual(path) {
        return None;
    }
    if path == home || path == Path::new("/") {
        return Some(this_pc());
    }
    path.parent().map(Path::to_path_buf)
}

/// O nome de um lugar (título da janela e das abas).
pub fn title_of(path: &Path, home: &Path, trash: &Path) -> String {
    if path == Path::new(THIS_PC) {
        return "This PC".into();
    }
    if path == Path::new(QUICK_ACCESS) {
        return "Quick access".into();
    }
    if path == trash {
        return "Trash".into();
    }
    if path == home {
        return "Home".into();
    }
    if path == Path::new("/") {
        return ROOT_NAME.into();
    }
    let name = path.file_name().map(|n| n.to_string_lossy().to_string());
    name.unwrap_or_else(|| path.display().to_string())
}

/// As partes clicáveis da barra de endereço:
/// - na pasta pessoal: `Home › Documents › 2026`;
/// - fora dela: `This PC › Local Disk (/) › usr › share`;
/// - nos lugares de mentira e na lixeira: só o nome.
pub fn breadcrumb(path: &Path, home: &Path, trash: &Path) -> Vec<(String, PathBuf)> {
    if is_virtual(path) || path == trash {
        return vec![(title_of(path, home, trash), path.to_path_buf())];
    }
    let mut parts = Vec::new();
    let root = if path.starts_with(home) {
        parts.push(("Home".to_string(), home.to_path_buf()));
        home.to_path_buf()
    } else {
        parts.push(("This PC".to_string(), this_pc()));
        parts.push((ROOT_NAME.to_string(), PathBuf::from("/")));
        PathBuf::from("/")
    };
    let mut current = root.clone();
    if let Ok(rest) = path.strip_prefix(&root) {
        for part in rest.components() {
            current = current.join(part);
            parts.push((part.as_os_str().to_string_lossy().into_owned(), current.clone()));
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> PathBuf {
        PathBuf::from("/home/ana")
    }

    #[test]
    fn til_vai_e_volta() {
        assert_eq!(expand_home("~", &home()), home());
        assert_eq!(expand_home("~/Documents", &home()), home().join("Documents"));
        assert_eq!(expand_home("/mnt/data", &home()), PathBuf::from("/mnt/data"));
        assert_eq!(contract_home(&home(), &home()), "~");
        assert_eq!(contract_home(&home().join("Music"), &home()), "~/Music");
        assert_eq!(contract_home(Path::new("/mnt/data"), &home()), "/mnt/data");
    }

    #[test]
    fn subir() {
        assert_eq!(parent(&home().join("Music"), &home()), Some(home()));
        assert_eq!(parent(&home(), &home()), Some(this_pc()));
        assert_eq!(parent(Path::new("/"), &home()), Some(this_pc()));
        assert_eq!(parent(Path::new("/usr"), &home()), Some(PathBuf::from("/")));
        assert_eq!(parent(&this_pc(), &home()), None);
        assert_eq!(parent(&quick_access(), &home()), None);
    }

    #[test]
    fn digitado_na_barra() {
        assert_eq!(typed_place(" This PC ", &home()), this_pc());
        assert_eq!(typed_place("quick access", &home()), quick_access());
        assert_eq!(typed_place("~/x", &home()), home().join("x"));
        assert!(!is_virtual(&typed_place("/etc", &home())));
        assert_eq!(start_place("home", &home()), home());
        assert_eq!(start_place("nada", &home()), this_pc());
    }

    #[test]
    fn partes_do_endereco() {
        let trash = PathBuf::from("/home/ana/.local/share/Trash/files");
        let names = |path: &Path| -> Vec<String> {
            breadcrumb(path, &home(), &trash)
                .into_iter()
                .map(|(label, _)| label)
                .collect()
        };
        assert_eq!(
            names(&home().join("Documents/2026")),
            ["Home", "Documents", "2026"]
        );
        assert_eq!(
            names(Path::new("/usr/share")),
            ["This PC", ROOT_NAME, "usr", "share"]
        );
        assert_eq!(names(Path::new("/")), ["This PC", ROOT_NAME]);
        assert_eq!(names(&this_pc()), ["This PC"]);
        assert_eq!(names(&trash), ["Trash"]);
        // Cada parte leva para o seu lugar.
        let parts = breadcrumb(Path::new("/usr/share"), &home(), &trash);
        assert_eq!(parts[0].1, this_pc());
        assert_eq!(parts[3].1, PathBuf::from("/usr/share"));
    }

    #[test]
    fn titulos() {
        let trash = PathBuf::from("/t");
        assert_eq!(title_of(&this_pc(), &home(), &trash), "This PC");
        assert_eq!(title_of(&home(), &home(), &trash), "Home");
        assert_eq!(title_of(Path::new("/"), &home(), &trash), ROOT_NAME);
        assert_eq!(title_of(&home().join("Music"), &home(), &trash), "Music");
    }
}
