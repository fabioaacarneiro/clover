//! O lugar "de mentira" **This PC** (os discos, como no Explorer++ e no Windows): não
//! é uma pasta de verdade; fica guardado como um caminho especial que nenhuma pasta
//! real tem (não começa com `/`), assim o resto do código (histórico, abas, árvore)
//! trata todos os lugares do mesmo jeito.
//!
//! Também: o `~`, o "subir" (↑), o texto da barra de endereço e os títulos.
//! Tudo puro (só contas com caminhos), com testes.

use std::path::{Path, PathBuf};

const THIS_PC: &str = "::this-pc";

/// O nome do disco do sistema (`/`), igual em todo lugar.
pub const ROOT_NAME: &str = "Local Disk (/)";

pub fn this_pc() -> PathBuf {
    PathBuf::from(THIS_PC)
}

/// É This PC (não dá para criar, colar nem apagar ali).
pub fn is_virtual(path: &Path) -> bool {
    path == Path::new(THIS_PC)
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

/// Onde a janela abre (opção `files.start`): `"home"` ou `"this_pc"`.
pub fn start_place(start: &str, home: &Path) -> PathBuf {
    match start {
        "this_pc" => this_pc(),
        _ => home.to_path_buf(),
    }
}

/// O que foi digitado na barra de endereço (aceita "This PC" e `~`).
pub fn typed_place(text: &str, home: &Path) -> PathBuf {
    let text = text.trim();
    if text.eq_ignore_ascii_case("this pc") {
        return this_pc();
    }
    expand_home(text, home)
}

/// O texto da barra de endereço: o caminho inteiro (como no Explorer++), ou o nome
/// do lugar de mentira.
pub fn address_text(path: &Path) -> String {
    if is_virtual(path) {
        return "This PC".into();
    }
    path.display().to_string()
}

/// O "subir" (↑): do disco do sistema sobe para This PC; de This PC não sobe.
pub fn parent(path: &Path) -> Option<PathBuf> {
    if is_virtual(path) {
        return None;
    }
    if path == Path::new("/") {
        return Some(this_pc());
    }
    path.parent().map(Path::to_path_buf)
}

/// O nome de um lugar (título da janela, das abas e da árvore).
pub fn title_of(path: &Path, home: &Path, trash: &Path) -> String {
    if is_virtual(path) {
        return "This PC".into();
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

#[cfg(test)]
mod tests {
    use super::*;

    fn home() -> PathBuf {
        PathBuf::from("/home/ana")
    }

    #[test]
    fn til() {
        assert_eq!(expand_home("~", &home()), home());
        assert_eq!(expand_home("~/Documents", &home()), home().join("Documents"));
        assert_eq!(expand_home("/mnt/data", &home()), PathBuf::from("/mnt/data"));
    }

    #[test]
    fn subir() {
        assert_eq!(parent(&home().join("Music")), Some(home()));
        assert_eq!(parent(&home()), Some(PathBuf::from("/home")));
        assert_eq!(parent(Path::new("/")), Some(this_pc()));
        assert_eq!(parent(Path::new("/usr")), Some(PathBuf::from("/")));
        assert_eq!(parent(&this_pc()), None);
    }

    #[test]
    fn digitado_na_barra_e_texto_dela() {
        assert_eq!(typed_place(" This PC ", &home()), this_pc());
        assert_eq!(typed_place("~/x", &home()), home().join("x"));
        assert!(!is_virtual(&typed_place("/etc", &home())));
        assert_eq!(start_place("this_pc", &home()), this_pc());
        assert_eq!(start_place("home", &home()), home());
        // O valor antigo "quick_access" abre a pasta pessoal.
        assert_eq!(start_place("quick_access", &home()), home());
        assert_eq!(address_text(&this_pc()), "This PC");
        assert_eq!(address_text(&home().join("Music")), "/home/ana/Music");
    }

    #[test]
    fn titulos() {
        let trash = PathBuf::from("/t");
        assert_eq!(title_of(&this_pc(), &home(), &trash), "This PC");
        assert_eq!(title_of(&home(), &home(), &trash), "Home");
        assert_eq!(title_of(&trash, &home(), &trash), "Trash");
        assert_eq!(title_of(Path::new("/"), &home(), &trash), ROOT_NAME);
        assert_eq!(title_of(&home().join("Music"), &home(), &trash), "Music");
    }
}
