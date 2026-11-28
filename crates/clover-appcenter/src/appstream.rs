//! O catálogo de apps da distro (AppStream): nomes bonitos, ícones, resumos,
//! descrições e categorias, como numa loja de apps. Usado pelo `appstreamcli`
//! (decisão D17: ferramentas de linha de comando; a saída é lida em funções puras).
//!
//! O `appstreamcli` sai no idioma do sistema; com `LC_ALL=C.UTF-8` as **chaves**
//! (`Name:`, `Package:`...) vêm sempre em inglês, e os nomes dos apps seguem o
//! idioma do usuário (`LANGUAGE`).
//!
//! Testes: com `CLOVER_PKG_BACKEND=fake` o catálogo é inventado e os ícones vêm de
//! `~/appstream-icons/` (o HOME de teste).

use std::path::PathBuf;
use std::process::Command;

/// Um app do catálogo.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Component {
    /// `org.gimp.GIMP`.
    pub id: String,
    /// `desktop-application`, `addon`, `font`...
    pub kind: String,
    pub name: String,
    pub summary: String,
    /// O pacote da distro que instala o app.
    pub package: String,
    /// O nome do ícone em cache (`gimp_gimp.png`).
    pub icon: Option<String>,
    /// Só com `--details`.
    pub description: String,
    pub categories: Vec<String>,
}

/// As categorias da página "Categories": (nome na tela, nome no AppStream).
pub const CATEGORIES: [(&str, &str); 10] = [
    ("Audio & video", "AudioVideo"),
    ("Development", "Development"),
    ("Education", "Education"),
    ("Games", "Game"),
    ("Graphics & photography", "Graphics"),
    ("Internet", "Network"),
    ("Office", "Office"),
    ("Science", "Science"),
    ("System", "System"),
    ("Utilities", "Utility"),
];

fn fake() -> bool {
    std::env::var("CLOVER_PKG_BACKEND").as_deref() == Ok("fake")
}

/// O catálogo existe neste computador (o `appstreamcli` está instalado)?
pub fn available() -> bool {
    if fake() {
        return true;
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| dir.join("appstreamcli").is_file())
}

/// Roda o `appstreamcli` com as chaves em inglês. Lento: chamar fora da linha da tela.
fn appstreamcli(args: &[&str]) -> String {
    let out = Command::new("appstreamcli")
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

/// Os apps (só os de abrir, não extensões nem fontes) que combinam com a busca.
pub fn search(query: &str) -> Vec<Component> {
    if fake() {
        let query = query.to_lowercase();
        let matches = |c: &Component| c.name.to_lowercase().contains(&query) || c.package.contains(&query);
        return fake_catalog().into_iter().filter(matches).collect();
    }
    only_apps(parse(&appstreamcli(&["search", query])))
}

/// Os apps de uma categoria do AppStream (`Graphics`).
pub fn category(name: &str) -> Vec<Component> {
    if fake() {
        let catalog = fake_catalog().into_iter();
        return catalog
            .filter(|c| c.categories.iter().any(|n| n == name))
            .collect();
    }
    let mut apps = only_apps(parse(&appstreamcli(&["list-categories", name])));
    apps.sort_by_key(|c| c.name.to_lowercase());
    apps
}

/// Tudo sobre um app (descrição e categorias).
pub fn details(id: &str) -> Option<Component> {
    if fake() {
        return fake_catalog().into_iter().find(|c| c.id == id);
    }
    parse(&appstreamcli(&["get", id, "--details"])).into_iter().next()
}

fn only_apps(list: Vec<Component>) -> Vec<Component> {
    let is_app = |c: &Component| c.kind == "desktop-application" && !c.package.is_empty();
    list.into_iter().filter(is_app).collect()
}

/// Onde está o ícone em cache (`gimp_gimp.png`) do catálogo, no maior tamanho.
pub fn icon_path(icon: &str) -> Option<PathBuf> {
    if fake() {
        let home = PathBuf::from(std::env::var_os("HOME")?);
        let path = home.join("appstream-icons").join(icon);
        return path.is_file().then_some(path);
    }
    let roots = [
        "/var/lib/swcatalog/icons",
        "/var/lib/app-info/icons",
        "/usr/share/swcatalog/icons",
    ];
    for root in roots {
        // Uma pasta por origem (`debian-trixie-main`), com os tamanhos dentro.
        let Ok(origins) = std::fs::read_dir(root) else {
            continue;
        };
        for origin in origins.flatten() {
            for size in ["128x128", "64x64", "48x48"] {
                let path = origin.path().join(size).join(icon);
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

/// Lê a saída do `appstreamcli` (`search`, `list-categories`, `get --details`): um
/// bloco por app, separados por `---`; valores longos continuam nas linhas de baixo
/// com dois espaços (as listas com `- `).
pub fn parse(text: &str) -> Vec<Component> {
    let mut list = Vec::new();
    let mut current = Component::default();
    // A chave que as linhas de continuação estão completando.
    let mut key = String::new();
    for line in text.lines() {
        if line.trim() == "---" {
            push_component(&mut list, std::mem::take(&mut current));
            key.clear();
            continue;
        }
        // Continuação: começa com dois espaços (a linha entre parágrafos pode vir vazia).
        if let Some(rest) = line.strip_prefix("  ") {
            continue_value(&mut current, &key, rest);
            continue;
        }
        if line.trim().is_empty() {
            continue_value(&mut current, &key, "");
            continue;
        }
        let Some((name, value)) = line.split_once(':') else {
            continue;
        };
        key = name.trim().to_string();
        set_value(&mut current, &key, value.trim());
    }
    push_component(&mut list, current);
    list
}

fn push_component(list: &mut Vec<Component>, component: Component) {
    if !component.id.is_empty() {
        list.push(component);
    }
}

/// `Chave: valor` na primeira linha.
fn set_value(c: &mut Component, key: &str, value: &str) {
    match key {
        "Identifier" => {
            // `org.gimp.GIMP [desktop-application]`
            let (id, kind) = value.split_once(" [").unwrap_or((value, ""));
            c.id = id.trim().to_string();
            c.kind = kind.trim_end_matches(']').to_string();
        }
        "Name" => c.name = value.to_string(),
        "Summary" => c.summary = value.to_string(),
        "Package" => c.package = value.to_string(),
        "Icon" => c.icon = Some(value.to_string()).filter(|v| !v.is_empty()),
        "Description" => c.description = value.to_string(),
        _ => {}
    }
}

/// Uma linha de continuação (começava com dois espaços).
fn continue_value(c: &mut Component, key: &str, rest: &str) {
    let text = rest.trim();
    match key {
        "Categories" => {
            if let Some(item) = text.strip_prefix("- ") {
                c.categories.push(item.trim().to_string());
            }
        }
        "Summary" => append(&mut c.summary, text),
        "Description" => {
            // Uma linha vazia separa parágrafos.
            if text.is_empty() {
                c.description.push_str("\n\n");
            } else {
                append(&mut c.description, text);
            }
        }
        _ => {}
    }
}

/// Junta um pedaço de texto com um espaço (sem espaço depois de uma quebra).
fn append(value: &mut String, text: &str) {
    if !value.is_empty() && !value.ends_with('\n') {
        value.push(' ');
    }
    value.push_str(text);
}

/// O catálogo dos testes.
fn fake_catalog() -> Vec<Component> {
    let app = |id: &str, name: &str, summary: &str, package: &str, category: &str| Component {
        id: id.into(),
        kind: "desktop-application".into(),
        name: name.into(),
        summary: summary.into(),
        package: package.into(),
        icon: Some(format!("{package}.png")),
        description: format!("{name} is a test app.\n\nIt does nothing."),
        categories: vec![category.into()],
    };
    vec![
        app(
            "org.gimp.GIMP",
            "GIMP",
            "Create images and edit photographs",
            "gimp",
            "Graphics",
        ),
        app(
            "org.inkscape.Inkscape",
            "Inkscape",
            "Vector graphics editor",
            "inkscape",
            "Graphics",
        ),
        app(
            "org.videolan.VLC",
            "VLC",
            "Play movies and music",
            "vlc",
            "AudioVideo",
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH: &str = "Identifier: org.gimp.GIMP.data_extras [addon]
Name: Extra files for GIMP
Summary: Patterns, gradients
Package: gimp-data-extras
---
Identifier: org.gimp.GIMP [desktop-application]
Name: GNU Image Manipulation Program
Summary: Create images and edit photographs
Package: gimp
Homepage: https://www.gimp.org/
Icon: gimp_gimp.png
---
Identifier: xsane.desktop [desktop-application]
Name: XSane
Summary:
  A program to scan images, use as fax
  and for text recognition.
Package: xsane
";

    #[test]
    fn busca_so_com_apps() {
        let all = parse(SEARCH);
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].kind, "addon");
        let apps = only_apps(all);
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].id, "org.gimp.GIMP");
        assert_eq!(apps[0].package, "gimp");
        assert_eq!(apps[0].icon.as_deref(), Some("gimp_gimp.png"));
        // Resumo em várias linhas vira uma só.
        assert_eq!(
            apps[1].summary,
            "A program to scan images, use as fax and for text recognition."
        );
        assert_eq!(apps[1].icon, None);
    }

    #[test]
    fn detalhes_com_descricao_e_categorias() {
        let text = "Identifier: org.gimp.GIMP [desktop-application]
Name: GIMP
Package: gimp
Description:
  GIMP is an acronym for GNU Image Manipulation Program.
  It is freely distributed.

  It has many capabilities.
Categories:
  - Graphics
  - 2DGraphics
Provided Items: ↓
  Binaries: gimp-3.0
";
        let c = &parse(text)[0];
        assert_eq!(
            c.description,
            "GIMP is an acronym for GNU Image Manipulation Program. It is freely distributed.\n\nIt has many capabilities."
        );
        assert_eq!(c.categories, ["Graphics", "2DGraphics"]);
    }

    #[test]
    fn vazio() {
        assert!(parse("").is_empty());
        assert!(parse("No component matching 'zzz' found.\n").is_empty());
    }
}
