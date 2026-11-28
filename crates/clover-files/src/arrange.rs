//! Ordenar e agrupar os itens da lista (View → Sort By, Group By). Sem desenho
//! (testado). As pastas ficam sempre antes dos arquivos, como no Explorer++.

use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::SystemTime;

use chrono::{Datelike, NaiveDate};

use crate::columns::{Column, cell_text};
use crate::listing::{Entry, kind_label};

/// Como agrupar os itens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GroupBy {
    None,
    Name,
    Type,
    Size,
    DateModified,
}

impl GroupBy {
    pub const ALL: [GroupBy; 5] = [
        GroupBy::None,
        GroupBy::Name,
        GroupBy::Type,
        GroupBy::Size,
        GroupBy::DateModified,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GroupBy::None => "(None)",
            GroupBy::Name => "Name",
            GroupBy::Type => "Type",
            GroupBy::Size => "Size",
            GroupBy::DateModified => "Date modified",
        }
    }

    /// O nome usado nos comandos (`group.size`).
    pub fn id(self) -> &'static str {
        match self {
            GroupBy::None => "none",
            GroupBy::Name => "name",
            GroupBy::Type => "type",
            GroupBy::Size => "size",
            GroupBy::DateModified => "date_modified",
        }
    }

    pub fn from_id(id: &str) -> Option<GroupBy> {
        GroupBy::ALL.into_iter().find(|g| g.id() == id)
    }
}

/// Ordena: pastas primeiro, depois pela coluna (`ascending` = de A a Z, do menor
/// para o maior, do mais velho para o mais novo). Empates: pelo nome.
pub fn sort_entries(entries: &mut [Entry], column: Column, ascending: bool, owners: &HashMap<u32, String>) {
    entries.sort_by(|a, b| {
        let folders_first = b.is_dir.cmp(&a.is_dir);
        let mut by_column = compare(a, b, column, owners);
        if !ascending {
            by_column = by_column.reverse();
        }
        folders_first.then(by_column).then_with(|| compare_names(a, b))
    });
}

/// Compara dois itens por uma coluna.
fn compare(a: &Entry, b: &Entry, column: Column, owners: &HashMap<u32, String>) -> Ordering {
    match column {
        Column::Name => compare_names(a, b),
        Column::Size => a.size.cmp(&b.size),
        Column::DateModified => a.modified.cmp(&b.modified),
        Column::DateCreated => a.created.cmp(&b.created),
        Column::Permissions => (a.mode & 0o777).cmp(&(b.mode & 0o777)),
        // As outras comparam o texto mostrado, sem diferenciar maiúsculas.
        _ => {
            let text_a = cell_text(a, column, owners, "").to_lowercase();
            let text_b = cell_text(b, column, owners, "").to_lowercase();
            text_a.cmp(&text_b)
        }
    }
}

fn compare_names(a: &Entry, b: &Entry) -> Ordering {
    a.name.to_lowercase().cmp(&b.name.to_lowercase())
}

/// Um grupo: o título e os índices dos itens (na ordem em que já estão).
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub title: String,
    pub items: Vec<usize>,
}

/// Separa os itens (já ordenados) em grupos. Os grupos vêm na ordem natural deles
/// (tamanhos do menor ao maior, datas da mais nova à mais velha, nomes e tipos em
/// ordem alfabética). Sem agrupar: um grupo só, sem título.
pub fn group_entries(entries: &[Entry], group_by: GroupBy, today: NaiveDate) -> Vec<Group> {
    if group_by == GroupBy::None {
        let items = (0..entries.len()).collect();
        return vec![Group {
            title: String::new(),
            items,
        }];
    }
    // (ordem do grupo, título) → itens
    let mut found: Vec<((u32, String), Vec<usize>)> = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let key = group_key(entry, group_by, today);
        match found.iter_mut().find(|(k, _)| *k == key) {
            Some((_, items)) => items.push(index),
            None => found.push((key, vec![index])),
        }
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    let mut groups = Vec::new();
    for ((_, title), items) in found {
        groups.push(Group { title, items });
    }
    groups
}

/// A ordem e o título do grupo de um item.
fn group_key(entry: &Entry, group_by: GroupBy, today: NaiveDate) -> (u32, String) {
    match group_by {
        GroupBy::None => (0, String::new()),
        GroupBy::Name => (0, name_group(&entry.name)),
        GroupBy::Type => (0, kind_label(entry)),
        GroupBy::Size => size_group(entry),
        GroupBy::DateModified => date_group(entry.modified, today),
    }
}

/// A primeira letra em maiúscula; números e símbolos ficam em "0–9" e "Other".
fn name_group(name: &str) -> String {
    match name.trim_start_matches('.').chars().next() {
        Some(c) if c.is_alphabetic() => c.to_uppercase().collect(),
        Some(c) if c.is_ascii_digit() => "0–9".into(),
        _ => "Other".into(),
    }
}

/// Os grupos de tamanho do Windows (pastas num grupo à parte, no começo).
fn size_group(entry: &Entry) -> (u32, String) {
    const KB: u64 = 1024;
    const MB: u64 = 1024 * KB;
    const GB: u64 = 1024 * MB;
    let (order, title) = match entry.size {
        _ if entry.is_dir => (0, "Folders"),
        0 => (1, "Empty (0 KB)"),
        size if size < 16 * KB => (2, "Tiny (0 - 16 KB)"),
        size if size < MB => (3, "Small (16 KB - 1 MB)"),
        size if size < 128 * MB => (4, "Medium (1 - 128 MB)"),
        size if size < GB => (5, "Large (128 MB - 1 GB)"),
        size if size < 4 * GB => (6, "Huge (1 - 4 GB)"),
        _ => (7, "Gigantic (> 4 GB)"),
    };
    (order, title.to_string())
}

/// Os grupos de data, do mais novo ao mais velho.
fn date_group(time: Option<SystemTime>, today: NaiveDate) -> (u32, String) {
    let Some(time) = time else {
        return (9, "Unknown".into());
    };
    let local: chrono::DateTime<chrono::Local> = time.into();
    let day = local.date_naive();
    let days_ago = (today - day).num_days();
    let (order, title) = if days_ago <= 0 {
        (0, "Today")
    } else if days_ago == 1 {
        (1, "Yesterday")
    } else if days_ago < 7 {
        (2, "Earlier this week")
    } else if day.year() == today.year() && day.month() == today.month() {
        (3, "Earlier this month")
    } else if day.year() == today.year() {
        (4, "Earlier this year")
    } else {
        (5, "A long time ago")
    };
    (order, title.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn file(name: &str, size: u64, days_ago: u64) -> Entry {
        let modified = SystemTime::now() - Duration::from_secs(days_ago * 86_400);
        Entry {
            name: name.into(),
            size,
            modified: Some(modified),
            ..Entry::default()
        }
    }

    fn folder(name: &str) -> Entry {
        Entry {
            name: name.into(),
            is_dir: true,
            ..Entry::default()
        }
    }

    fn names(entries: &[Entry]) -> Vec<&str> {
        entries.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn ordenar_com_pastas_primeiro() {
        let owners = HashMap::new();
        let mut list = vec![
            file("b.txt", 10, 0),
            folder("Zeta"),
            file("A.txt", 30, 5),
            folder("alpha"),
        ];
        sort_entries(&mut list, Column::Name, true, &owners);
        assert_eq!(names(&list), ["alpha", "Zeta", "A.txt", "b.txt"]);
        sort_entries(&mut list, Column::Name, false, &owners);
        assert_eq!(names(&list), ["Zeta", "alpha", "b.txt", "A.txt"]);
        sort_entries(&mut list, Column::Size, false, &owners);
        assert_eq!(names(&list), ["alpha", "Zeta", "A.txt", "b.txt"]);
        // Data: do mais velho para o mais novo.
        sort_entries(&mut list, Column::DateModified, true, &owners);
        assert_eq!(names(&list)[2..], ["A.txt", "b.txt"]);
        sort_entries(&mut list, Column::Type, true, &owners);
        assert_eq!(names(&list)[2..], ["A.txt", "b.txt"]);
    }

    #[test]
    fn grupos_de_tamanho_e_nome() {
        let today = chrono::Local::now().date_naive();
        let list = vec![
            folder("Docs"),
            file("empty", 0, 0),
            file("big.iso", 5 * 1024 * 1024 * 1024, 0),
            file("a", 100, 0),
        ];
        let groups = group_entries(&list, GroupBy::Size, today);
        let titles: Vec<&str> = groups.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(
            titles,
            ["Folders", "Empty (0 KB)", "Tiny (0 - 16 KB)", "Gigantic (> 4 GB)"]
        );
        assert_eq!(groups[2].items, [3]);
        let groups = group_entries(&list, GroupBy::Name, today);
        let titles: Vec<&str> = groups.iter().map(|g| g.title.as_str()).collect();
        assert_eq!(titles, ["A", "B", "D", "E"]);
        // Sem agrupar: um grupo só com todos, na ordem.
        let groups = group_entries(&list, GroupBy::None, today);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].items, [0, 1, 2, 3]);
    }

    #[test]
    fn grupos_de_data() {
        let today = NaiveDate::from_ymd_opt(2026, 11, 28).unwrap();
        let at = |y, m, d| {
            let date = NaiveDate::from_ymd_opt(y, m, d)
                .unwrap()
                .and_hms_opt(12, 0, 0)
                .unwrap();
            let local = date.and_local_timezone(chrono::Local).unwrap();
            Some(SystemTime::from(local))
        };
        assert_eq!(date_group(at(2026, 11, 28), today).1, "Today");
        assert_eq!(date_group(at(2026, 11, 27), today).1, "Yesterday");
        assert_eq!(date_group(at(2026, 11, 24), today).1, "Earlier this week");
        assert_eq!(date_group(at(2026, 11, 3), today).1, "Earlier this month");
        assert_eq!(date_group(at(2026, 2, 1), today).1, "Earlier this year");
        assert_eq!(date_group(at(2020, 1, 1), today).1, "A long time ago");
        assert_eq!(date_group(None, today).1, "Unknown");
        assert_eq!(name_group(".bashrc"), "B");
        assert_eq!(name_group("2026.txt"), "0–9");
        assert_eq!(name_group("_x"), "Other");
    }
}
