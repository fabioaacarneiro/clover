//! Atributos de um item (pasta, oculto, programa, só leitura, link), usados pela busca
//! (Tools → Search) e pelas cores por regra (Tools → Customize Colors). No Explorer++
//! são os atributos do Windows (Hidden, Read-only, System...); aqui, os do Linux.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use crate::listing::Entry;

/// O que se sabe de um item para comparar com um atributo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemFacts {
    pub is_dir: bool,
    pub is_link: bool,
    /// O nome começa com ponto.
    pub hidden: bool,
    /// Arquivo com permissão de rodar.
    pub executable: bool,
    /// Sem permissão de escrita para o dono.
    pub read_only: bool,
}

impl ItemFacts {
    /// Os fatos de um item já lido da pasta.
    pub fn of_entry(entry: &Entry) -> ItemFacts {
        ItemFacts {
            is_dir: entry.is_dir,
            is_link: entry.is_link,
            hidden: entry.name.starts_with('.'),
            executable: entry.executable,
            read_only: entry.mode & 0o200 == 0,
        }
    }

    /// Os fatos de um caminho (`None` se ele sumiu). Um link para pasta conta como
    /// pasta e como link.
    pub fn of_path(path: &Path) -> Option<ItemFacts> {
        let link_meta = std::fs::symlink_metadata(path).ok()?;
        let meta = std::fs::metadata(path).unwrap_or(link_meta.clone());
        let mode = meta.permissions().mode();
        let hidden = path
            .file_name()
            .is_some_and(|n| n.to_string_lossy().starts_with('.'));
        Some(ItemFacts {
            is_dir: meta.is_dir(),
            is_link: link_meta.file_type().is_symlink(),
            hidden,
            executable: !meta.is_dir() && mode & 0o111 != 0,
            read_only: mode & 0o200 == 0,
        })
    }
}

/// Um atributo procurado (ou "qualquer um").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Attribute {
    #[default]
    Any,
    Folder,
    File,
    Hidden,
    Executable,
    ReadOnly,
    Link,
}

impl Attribute {
    /// Todos, na ordem das listas de escolha.
    pub const ALL: [Attribute; 7] = [
        Attribute::Any,
        Attribute::Folder,
        Attribute::File,
        Attribute::Hidden,
        Attribute::Executable,
        Attribute::ReadOnly,
        Attribute::Link,
    ];

    /// O nome mostrado na tela.
    pub fn label(self) -> &'static str {
        match self {
            Attribute::Any => "Any",
            Attribute::Folder => "Folder",
            Attribute::File => "File",
            Attribute::Hidden => "Hidden",
            Attribute::Executable => "Executable",
            Attribute::ReadOnly => "Read-only",
            Attribute::Link => "Link",
        }
    }

    /// O nome nas regras de cor do `config.lua` (`"*.sh [executable] = #..."`).
    pub fn id(self) -> &'static str {
        match self {
            Attribute::Any => "any",
            Attribute::Folder => "folder",
            Attribute::File => "file",
            Attribute::Hidden => "hidden",
            Attribute::Executable => "executable",
            Attribute::ReadOnly => "read-only",
            Attribute::Link => "link",
        }
    }

    pub fn from_id(id: &str) -> Option<Attribute> {
        let id = id.trim().to_lowercase();
        Attribute::ALL.into_iter().find(|a| a.id() == id)
    }

    /// O lugar na lista `ALL` (para as listas de escolha).
    pub fn index(self) -> usize {
        Attribute::ALL.iter().position(|a| *a == self).unwrap_or(0)
    }

    /// Os nomes de todos, para os botões de opção.
    pub fn labels() -> Vec<&'static str> {
        Attribute::ALL.iter().map(|a| a.label()).collect()
    }

    /// O item tem este atributo?
    pub fn matches(self, facts: &ItemFacts) -> bool {
        match self {
            Attribute::Any => true,
            Attribute::Folder => facts.is_dir,
            Attribute::File => !facts.is_dir,
            Attribute::Hidden => facts.hidden,
            Attribute::Executable => facts.executable,
            Attribute::ReadOnly => facts.read_only,
            Attribute::Link => facts.is_link,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atributos_casam() {
        let script = ItemFacts {
            executable: true,
            ..ItemFacts::default()
        };
        assert!(Attribute::Any.matches(&script));
        assert!(Attribute::File.matches(&script));
        assert!(Attribute::Executable.matches(&script));
        assert!(!Attribute::Folder.matches(&script));
        assert!(!Attribute::Hidden.matches(&script));
        for attribute in Attribute::ALL {
            assert_eq!(Attribute::from_id(attribute.id()), Some(attribute));
            assert_eq!(Attribute::ALL[attribute.index()], attribute);
        }
        assert_eq!(Attribute::from_id(" Read-Only "), Some(Attribute::ReadOnly));
        assert_eq!(Attribute::from_id("system"), None);
    }

    #[test]
    fn fatos_de_um_caminho() {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::write(d.join(".secret"), "x").unwrap();
        std::fs::set_permissions(d.join(".secret"), std::fs::Permissions::from_mode(0o444)).unwrap();
        std::os::unix::fs::symlink(d, d.join("link")).unwrap();
        let secret = ItemFacts::of_path(&d.join(".secret")).unwrap();
        assert!(secret.hidden && secret.read_only && !secret.is_dir && !secret.executable);
        let link = ItemFacts::of_path(&d.join("link")).unwrap();
        assert!(link.is_link && link.is_dir);
        assert_eq!(ItemFacts::of_path(&d.join("nothing")), None);
    }
}
