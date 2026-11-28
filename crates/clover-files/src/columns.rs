//! As colunas da lista em detalhes: quais existem, o título, a largura inicial e o
//! texto de cada item em cada coluna. Sem desenho (testado).

use std::collections::HashMap;
use std::time::SystemTime;

use crate::listing::{Entry, human_size, kind_label};

/// Uma coluna da lista em detalhes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Column {
    Name,
    Type,
    Size,
    DateModified,
    DateCreated,
    Permissions,
    Owner,
    /// Só na lixeira: a pasta de onde o item veio.
    OriginalLocation,
}

/// As colunas que dá para escolher (View → Select Columns), na ordem inicial.
pub const CHOOSABLE: [Column; 7] = [
    Column::Name,
    Column::Type,
    Column::Size,
    Column::DateModified,
    Column::DateCreated,
    Column::Permissions,
    Column::Owner,
];

impl Column {
    pub fn title(self) -> &'static str {
        match self {
            Column::Name => "Name",
            Column::Type => "Type",
            Column::Size => "Size",
            Column::DateModified => "Date modified",
            Column::DateCreated => "Date created",
            Column::Permissions => "Permissions",
            Column::Owner => "Owner",
            Column::OriginalLocation => "Original location",
        }
    }

    /// O nome usado nos comandos (`sort.date_modified`, `column.owner`).
    pub fn id(self) -> &'static str {
        match self {
            Column::Name => "name",
            Column::Type => "type",
            Column::Size => "size",
            Column::DateModified => "date_modified",
            Column::DateCreated => "date_created",
            Column::Permissions => "permissions",
            Column::Owner => "owner",
            Column::OriginalLocation => "original_location",
        }
    }

    pub fn from_id(id: &str) -> Option<Column> {
        let all = CHOOSABLE.iter().chain(std::iter::once(&Column::OriginalLocation));
        all.copied().find(|c| c.id() == id)
    }

    pub fn default_width(self) -> f32 {
        match self {
            Column::Name => 280.0,
            Column::Type => 150.0,
            Column::Size => 90.0,
            Column::DateModified | Column::DateCreated => 140.0,
            Column::Permissions => 110.0,
            Column::Owner => 90.0,
            Column::OriginalLocation => 260.0,
        }
    }

    /// Começa visível (as quatro do Explorer++).
    pub fn visible_by_default(self) -> bool {
        matches!(
            self,
            Column::Name | Column::Type | Column::Size | Column::DateModified
        )
    }
}

/// Uma coluna com o que o usuário escolheu: se aparece e a largura.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnSetting {
    pub column: Column,
    pub visible: bool,
    pub width: f32,
}

/// As colunas no começo (as escolhíveis, na ordem; as quatro do Explorer++ visíveis).
pub fn default_columns() -> Vec<ColumnSetting> {
    let mut list = Vec::new();
    for column in CHOOSABLE {
        list.push(ColumnSetting {
            column,
            visible: column.visible_by_default(),
            width: column.default_width(),
        });
    }
    list
}

/// O texto de um item numa coluna. `owners`: número do dono → nome; `origin`: na
/// lixeira, a pasta de onde o item veio.
pub fn cell_text(entry: &Entry, column: Column, owners: &HashMap<u32, String>, origin: &str) -> String {
    match column {
        Column::Name => entry.name.clone(),
        Column::Type => kind_label(entry),
        Column::Size if entry.is_dir => String::new(),
        Column::Size => human_size(entry.size),
        Column::DateModified => entry.modified.map(format_date).unwrap_or_default(),
        Column::DateCreated => entry.created.map(format_date).unwrap_or_default(),
        Column::Permissions => permissions_text(entry.mode, entry.is_dir),
        Column::Owner => match owners.get(&entry.uid) {
            Some(name) => name.clone(),
            None => entry.uid.to_string(),
        },
        Column::OriginalLocation => origin.to_string(),
    }
}

/// A data no formato curto `2026-11-28 14:03` (hora local).
pub fn format_date(time: SystemTime) -> String {
    let local: chrono::DateTime<chrono::Local> = time.into();
    local.format("%Y-%m-%d %H:%M").to_string()
}

/// As permissões como no `ls -l`: `drwxr-xr-x`.
pub fn permissions_text(mode: u32, is_dir: bool) -> String {
    let mut text = String::from(if is_dir { "d" } else { "-" });
    // Dono, grupo e outros: 3 bits cada, do mais alto para o mais baixo.
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 0o7;
        text.push(if bits & 0o4 != 0 { 'r' } else { '-' });
        text.push(if bits & 0o2 != 0 { 'w' } else { '-' });
        text.push(if bits & 0o1 != 0 { 'x' } else { '-' });
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permissoes_como_no_ls() {
        assert_eq!(permissions_text(0o755, true), "drwxr-xr-x");
        assert_eq!(permissions_text(0o100644, false), "-rw-r--r--");
        assert_eq!(permissions_text(0o600, false), "-rw-------");
    }

    #[test]
    fn textos_das_celulas() {
        let mut owners = HashMap::new();
        owners.insert(1000, "ana".to_string());
        let entry = Entry {
            name: "notes.txt".into(),
            size: 2048,
            mode: 0o644,
            uid: 1000,
            ..Entry::default()
        };
        assert_eq!(cell_text(&entry, Column::Name, &owners, ""), "notes.txt");
        assert_eq!(cell_text(&entry, Column::Size, &owners, ""), "2 KB");
        assert_eq!(cell_text(&entry, Column::Owner, &owners, ""), "ana");
        assert_eq!(cell_text(&entry, Column::Permissions, &owners, ""), "-rw-r--r--");
        assert_eq!(
            cell_text(&entry, Column::OriginalLocation, &owners, "/home/ana"),
            "/home/ana"
        );
        // Dono sem nome conhecido: o número.
        let other = Entry {
            uid: 42,
            ..entry.clone()
        };
        assert_eq!(cell_text(&other, Column::Owner, &owners, ""), "42");
        // Pasta não tem tamanho.
        let folder = Entry {
            is_dir: true,
            ..entry
        };
        assert_eq!(cell_text(&folder, Column::Size, &owners, ""), "");
    }

    #[test]
    fn colunas_iniciais_e_nomes() {
        let columns = default_columns();
        let visible: Vec<&str> = columns
            .iter()
            .filter(|c| c.visible)
            .map(|c| c.column.title())
            .collect();
        assert_eq!(visible, ["Name", "Type", "Size", "Date modified"]);
        assert_eq!(Column::from_id("date_created"), Some(Column::DateCreated));
        assert_eq!(
            Column::from_id("original_location"),
            Some(Column::OriginalLocation)
        );
        assert_eq!(Column::from_id("nada"), None);
    }
}
