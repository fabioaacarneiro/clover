//! Apps instalados e os ícones deles, pelas regras do freedesktop.org:
//! - os apps vêm dos arquivos `.desktop` em `applications/` (nome, comando, ícone);
//! - os ícones vêm dos temas em `icons/` (o escolhido, depois o `hicolor`) e de
//!   `/usr/share/pixmaps`.
//!
//! Aqui só se acham arquivos e se lê texto; desenhar o ícone é com o `clover-draw`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Um app (o que interessa de um arquivo `.desktop`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesktopEntry {
    /// Nome do arquivo sem `.desktop` (ex.: `org.kde.konsole`).
    pub id: String,
    pub name: String,
    pub exec: String,
    pub icon: String,
    /// `StartupWMClass`: o nome que a janela do app usa (quando difere do arquivo).
    pub wm_class: String,
    /// `NoDisplay=true` ou `Hidden=true`: não aparece nos menus.
    pub hidden: bool,
    pub path: PathBuf,
}

/// Pastas de dados do sistema e do usuário (`XDG_DATA_HOME` primeiro).
pub fn data_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    match std::env::var_os("XDG_DATA_HOME") {
        Some(d) => dirs.push(PathBuf::from(d)),
        None => {
            if let Some(home) = std::env::var_os("HOME") {
                dirs.push(PathBuf::from(home).join(".local/share"));
            }
        }
    }
    let system = std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    for d in system.split(':').filter(|d| !d.is_empty()) {
        dirs.push(PathBuf::from(d));
    }
    dirs
}

/// Lê o grupo `[Desktop Entry]` de um arquivo `.desktop`.
pub fn parse_desktop_entry(text: &str, id: &str, path: &Path) -> DesktopEntry {
    let mut entry = DesktopEntry {
        id: id.to_string(),
        path: path.to_path_buf(),
        ..Default::default()
    };
    let mut in_main_group = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_main_group = line == "[Desktop Entry]";
            continue;
        }
        if !in_main_group {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let value = value.trim().to_string();
        match key.trim() {
            "Name" => entry.name = value,
            "Exec" => entry.exec = value,
            "Icon" => entry.icon = value,
            "StartupWMClass" => entry.wm_class = value,
            "NoDisplay" | "Hidden" if value == "true" => entry.hidden = true,
            _ => {}
        }
    }
    entry
}

/// Todos os apps instalados (um arquivo do usuário esconde o do sistema com o mesmo id).
pub fn desktop_entries(dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let mut by_id: HashMap<String, DesktopEntry> = HashMap::new();
    // Do sistema para o usuário: o que vem depois substitui.
    for dir in dirs.iter().rev() {
        let Ok(files) = std::fs::read_dir(dir.join("applications")) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else {
                continue;
            };
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            by_id.insert(id.clone(), parse_desktop_entry(&text, &id, &path));
        }
    }
    let mut list: Vec<DesktopEntry> = by_id.into_values().collect();
    list.sort_by_key(|e| e.name.to_lowercase());
    list
}

/// As sessões gráficas instaladas (`wayland-sessions/*.desktop`), para a tela de
/// login escolher (clover, outras).
pub fn sessions(dirs: &[PathBuf]) -> Vec<DesktopEntry> {
    let mut out: Vec<DesktopEntry> = Vec::new();
    for dir in dirs {
        let Ok(files) = std::fs::read_dir(dir.join("wayland-sessions")) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            let Some(id) = path.file_stem().and_then(|s| s.to_str()).map(str::to_string) else {
                continue;
            };
            if out.iter().any(|e| e.id == id) {
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let entry = parse_desktop_entry(&text, &id, &path);
            if !entry.exec.is_empty() && !entry.hidden {
                out.push(entry);
            }
        }
    }
    // O clover primeiro; o resto em ordem alfabética.
    out.sort_by_key(|e| (e.id != "clover", e.name.to_lowercase()));
    out
}

/// O app de uma janela, pelo `app_id` dela (o nome do arquivo, o `StartupWMClass` ou o
/// final do id, sem diferenciar maiúsculas).
pub fn entry_for_app_id<'a>(entries: &'a [DesktopEntry], app_id: &str) -> Option<&'a DesktopEntry> {
    if app_id.is_empty() {
        return None;
    }
    let wanted = app_id.to_lowercase();
    let last_part = |id: &str| id.rsplit('.').next().unwrap_or(id).to_lowercase();
    entries
        .iter()
        .find(|e| e.id.to_lowercase() == wanted)
        .or_else(|| entries.iter().find(|e| e.wm_class.to_lowercase() == wanted))
        .or_else(|| entries.iter().find(|e| last_part(&e.id) == last_part(&wanted)))
}

/// As pastas de contexto dos temas de ícones (apps primeiro: é o pedido mais comum).
const CONTEXTS: [&str; 8] = [
    "apps",
    "places",
    "mimes",
    "devices",
    "actions",
    "status",
    "categories",
    "preferences",
];

/// O arquivo do ícone `name` (PNG ou SVG) perto do tamanho `size`, no tema `theme`,
/// nos temas que ele herda (`Inherits=` do `index.theme`), no `hicolor` e em
/// `/usr/share/pixmaps`. `name` pode ser um caminho completo.
///
/// Sem a pasta do tamanho pedido, o vetor (`scalable`) vem antes dos outros tamanhos:
/// ele fica bom em qualquer tamanho.
pub fn find_icon(name: &str, size: u32, theme: &str, dirs: &[PathBuf]) -> Option<PathBuf> {
    if name.is_empty() {
        return None;
    }
    let as_path = Path::new(name);
    if as_path.is_absolute() {
        return as_path.is_file().then(|| as_path.to_path_buf());
    }
    let mut roots: Vec<PathBuf> = dirs.iter().map(|d| d.join("icons")).collect();
    if let Some(home) = std::env::var_os("HOME") {
        roots.push(PathBuf::from(home).join(".icons"));
    }
    for theme in theme_chain(theme, &roots) {
        if let Some(path) = find_in_theme(name, size, &theme, &roots) {
            return Some(path);
        }
    }
    for root in dirs {
        for ext in ["png", "svg"] {
            let file = root.join("pixmaps").join(format!("{name}.{ext}"));
            if file.is_file() {
                return Some(file);
            }
        }
    }
    None
}

/// O tema escolhido, os que ele herda (em ordem) e, por último, o `hicolor`.
fn theme_chain(theme: &str, roots: &[PathBuf]) -> Vec<String> {
    let mut chain: Vec<String> = Vec::new();
    let mut waiting = vec![theme.to_string()];
    while !waiting.is_empty() {
        let next = waiting.remove(0);
        if next.is_empty() || chain.contains(&next) {
            continue;
        }
        waiting.extend(inherits(&next, roots));
        chain.push(next);
    }
    chain.retain(|t| t != "hicolor");
    chain.push("hicolor".into());
    chain
}

/// Os temas da linha `Inherits=` do `index.theme` de `theme`.
fn inherits(theme: &str, roots: &[PathBuf]) -> Vec<String> {
    for root in roots {
        let Ok(text) = std::fs::read_to_string(root.join(theme).join("index.theme")) else {
            continue;
        };
        let line = text.lines().find_map(|l| l.trim().strip_prefix("Inherits="));
        let names = line
            .unwrap_or("")
            .split(',')
            .map(str::trim)
            .filter(|n| !n.is_empty());
        return names.map(String::from).collect();
    }
    Vec::new()
}

/// Procura `name` num tema, em todas as pastas de contexto. Os temas arrumam as
/// pastas de dois jeitos: `48x48/apps/` (Adwaita, hicolor) ou `apps/48/` (Breeze, Win11).
fn find_in_theme(name: &str, size: u32, theme: &str, roots: &[PathBuf]) -> Option<PathBuf> {
    let sizes = [48, 64, 128, 256, 32, 24, 22, 16];
    for root in roots {
        let base = root.join(theme);
        if !base.is_dir() {
            continue;
        }
        for context in CONTEXTS {
            let mut candidates = vec![
                base.join(format!("{size}x{size}/{context}")),
                base.join(format!("{context}/{size}")),
                base.join(format!("scalable/{context}")),
                base.join(format!("{context}/scalable")),
            ];
            for s in sizes {
                candidates.push(base.join(format!("{s}x{s}/{context}")));
                candidates.push(base.join(format!("{context}/{s}")));
            }
            for dir in candidates {
                for ext in ["png", "svg"] {
                    let file = dir.join(format!("{name}.{ext}"));
                    if file.is_file() {
                        return Some(file);
                    }
                }
            }
        }
    }
    None
}

/// O comando para abrir o app: o `Exec` sem os códigos de arquivo (`%f`, `%U`...),
/// que só fazem sentido ao abrir um arquivo. `%%` vira `%`.
pub fn launch_command(exec: &str) -> String {
    let mut out = String::new();
    let mut chars = exec.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        // `%%` vira `%`; qualquer outro código (%f %F %u %U %i %c %k...) sai.
        if chars.next() == Some('%') {
            out.push('%');
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Os apps que aparecem nos menus (sem os escondidos e sem comando).
pub fn menu_entries(entries: &[DesktopEntry]) -> Vec<DesktopEntry> {
    entries
        .iter()
        .filter(|e| !e.hidden && !e.exec.is_empty() && !e.name.is_empty())
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: &Path, text: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    #[test]
    fn session_list() {
        let dir = tempfile::tempdir().unwrap();
        write(
            &dir.path().join("wayland-sessions/sway.desktop"),
            "[Desktop Entry]\nName=Sway\nExec=sway\n",
        );
        write(
            &dir.path().join("wayland-sessions/clover.desktop"),
            "[Desktop Entry]\nName=clover\nExec=clover-session\n",
        );
        let list = sessions(&[dir.path().to_path_buf()]);
        let names: Vec<&str> = list.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["clover", "Sway"]);
    }

    #[test]
    fn launch() {
        assert_eq!(launch_command("konsole %u"), "konsole");
        assert_eq!(launch_command("firefox-esr %U --new"), "firefox-esr --new");
        assert_eq!(launch_command("app --rate=50%%"), "app --rate=50%");
        assert_eq!(launch_command("gimp-2.10 %F %i"), "gimp-2.10");
    }

    #[test]
    fn parse() {
        let text = "[Desktop Entry]\nName=Konsole\nExec=konsole %u\nIcon=utilities-terminal\n\
                    StartupWMClass=konsole\n[Desktop Action new]\nName=New Window\n";
        let e = parse_desktop_entry(text, "org.kde.konsole", Path::new("/x"));
        assert_eq!(e.name, "Konsole");
        assert_eq!(e.exec, "konsole %u");
        assert_eq!(e.icon, "utilities-terminal");
        assert_eq!(e.wm_class, "konsole");
        assert!(!e.hidden);
        let hidden = parse_desktop_entry("[Desktop Entry]\nName=X\nNoDisplay=true\n", "x", Path::new("/x"));
        assert!(hidden.hidden);
    }

    #[test]
    fn entries_and_lookup() {
        let dir = tempfile::tempdir().unwrap();
        let system = dir.path().join("system");
        let user = dir.path().join("user");
        write(
            &system.join("applications/org.kde.konsole.desktop"),
            "[Desktop Entry]\nName=Konsole\nIcon=sys\n",
        );
        write(
            &system.join("applications/firefox-esr.desktop"),
            "[Desktop Entry]\nName=Firefox\nStartupWMClass=firefox\n",
        );
        // O do usuário substitui o do sistema.
        write(
            &user.join("applications/org.kde.konsole.desktop"),
            "[Desktop Entry]\nName=My Konsole\nIcon=mine\n",
        );
        let entries = desktop_entries(&[user, system]);
        assert_eq!(entries.len(), 2);
        assert_eq!(
            entry_for_app_id(&entries, "org.kde.konsole").unwrap().icon,
            "mine"
        );
        assert_eq!(entry_for_app_id(&entries, "Firefox").unwrap().id, "firefox-esr");
        assert_eq!(entry_for_app_id(&entries, "konsole").unwrap().name, "My Konsole");
        assert!(entry_for_app_id(&entries, "nothing").is_none());
        assert!(entry_for_app_id(&entries, "").is_none());
    }

    #[test]
    fn icons() {
        let dir = tempfile::tempdir().unwrap();
        let data = dir.path().to_path_buf();
        write(&data.join("icons/hicolor/48x48/apps/a.png"), "png");
        write(&data.join("icons/hicolor/scalable/apps/b.svg"), "svg");
        write(&data.join("icons/breeze/apps/48/a.svg"), "svg");
        write(&data.join("pixmaps/c.png"), "png");
        let dirs = vec![data.clone()];
        assert!(
            find_icon("a", 48, "", &dirs)
                .unwrap()
                .ends_with("hicolor/48x48/apps/a.png")
        );
        assert!(
            find_icon("a", 48, "breeze", &dirs)
                .unwrap()
                .ends_with("breeze/apps/48/a.svg")
        );
        assert!(
            find_icon("b", 32, "", &dirs)
                .unwrap()
                .ends_with("scalable/apps/b.svg")
        );
        assert!(find_icon("c", 48, "", &dirs).unwrap().ends_with("pixmaps/c.png"));
        assert!(find_icon("zzz", 48, "", &dirs).is_none());
        // Outros contextos e herança: o Win11-dark herda do Base; sem o tamanho
        // pedido, o vetor vem antes dos outros tamanhos.
        write(
            &data.join("icons/Win11-dark/index.theme"),
            "[Icon Theme]\nInherits=Base,hicolor\n",
        );
        write(&data.join("icons/Win11-dark/places/scalable/folder.svg"), "svg");
        write(&data.join("icons/Win11-dark/places/16/folder.svg"), "svg");
        write(&data.join("icons/Base/mimes/scalable/text-x-generic.svg"), "svg");
        assert!(
            find_icon("folder", 48, "Win11-dark", &dirs)
                .unwrap()
                .ends_with("Win11-dark/places/scalable/folder.svg")
        );
        assert!(
            find_icon("folder", 16, "Win11-dark", &dirs)
                .unwrap()
                .ends_with("Win11-dark/places/16/folder.svg")
        );
        assert!(
            find_icon("text-x-generic", 48, "Win11-dark", &dirs)
                .unwrap()
                .ends_with("Base/mimes/scalable/text-x-generic.svg")
        );
        assert_eq!(
            theme_chain("Win11-dark", &[data.join("icons")]),
            ["Win11-dark", "Base", "hicolor"]
        );
        let absolute = data.join("pixmaps/c.png");
        assert_eq!(
            find_icon(absolute.to_str().unwrap(), 48, "", &dirs),
            Some(absolute)
        );
    }
}
