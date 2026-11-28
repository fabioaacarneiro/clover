//! As abas lembradas entre uma vez e outra (como o "Load previous tabs" do
//! Explorer++): o lugar de cada aba, o modo de visão, a ordem, os grupos, o nome
//! próprio e as travas, num arquivo de texto em
//! `~/.local/state/clover/files-tabs` (uma aba por linha, campos separados por TAB).
//!
//! Não é configuração (o usuário não escreve isto): por isso fica fora do `config.lua`.

use std::path::{Path, PathBuf};

use crate::arrange::GroupBy;
use crate::columns::Column;
use crate::tab::Tab;
use crate::view_mode::ViewMode;

/// O que se guarda de uma aba.
#[derive(Clone, Debug, PartialEq)]
pub struct SavedTab {
    pub location: PathBuf,
    pub view: ViewMode,
    pub sort: Column,
    pub ascending: bool,
    pub group_by: GroupBy,
    pub custom_name: Option<String>,
    pub locked: bool,
    pub address_locked: bool,
    /// Era a aba aberta.
    pub active: bool,
}

impl SavedTab {
    pub fn from_tab(tab: &Tab, active: bool) -> SavedTab {
        SavedTab {
            location: tab.location.clone(),
            view: tab.view,
            sort: tab.sort,
            ascending: tab.ascending,
            group_by: tab.group_by,
            custom_name: tab.custom_name.clone(),
            locked: tab.locked,
            address_locked: tab.address_locked,
            active,
        }
    }

    /// Uma aba nova com o que foi guardado (os itens são lidos depois).
    pub fn to_tab(&self) -> Tab {
        let mut tab = Tab::new(self.location.clone());
        tab.view = self.view;
        tab.sort = self.sort;
        tab.ascending = self.ascending;
        tab.group_by = self.group_by;
        tab.custom_name = self.custom_name.clone();
        tab.locked = self.locked;
        tab.address_locked = self.address_locked;
        tab
    }
}

/// O arquivo das abas.
pub fn state_file() -> PathBuf {
    let state = std::env::var_os("XDG_STATE_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".local/state")))
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    state.join("clover").join("files-tabs")
}

/// Lê as abas guardadas (nenhuma se o arquivo não existe ou está estragado).
pub fn load(path: &Path) -> Vec<SavedTab> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    parse(&text)
}

/// Grava as abas (cria a pasta se precisar).
pub fn save(path: &Path, tabs: &[SavedTab]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, to_text(tabs))
}

/// O texto do arquivo: uma linha por aba.
pub fn to_text(tabs: &[SavedTab]) -> String {
    let mut text = String::new();
    for tab in tabs {
        let fields = [
            flag(tab.active),
            tab.view.id().to_string(),
            tab.sort.id().to_string(),
            flag(tab.ascending),
            tab.group_by.id().to_string(),
            flag(tab.locked),
            flag(tab.address_locked),
            clean(tab.custom_name.as_deref().unwrap_or("")),
            clean(&tab.location.to_string_lossy()),
        ];
        text.push_str(&fields.join("\t"));
        text.push('\n');
    }
    text
}

/// Lê o texto; linhas que não se entendem são puladas.
pub fn parse(text: &str) -> Vec<SavedTab> {
    let mut tabs = Vec::new();
    for line in text.lines() {
        if let Some(tab) = parse_line(line) {
            tabs.push(tab);
        }
    }
    tabs
}

fn parse_line(line: &str) -> Option<SavedTab> {
    let fields: Vec<&str> = line.split('\t').collect();
    let [
        active,
        view,
        sort,
        ascending,
        group,
        locked,
        address_locked,
        name,
        location,
    ] = fields[..]
    else {
        return None;
    };
    if location.is_empty() {
        return None;
    }
    Some(SavedTab {
        location: PathBuf::from(location),
        view: ViewMode::from_id(view)?,
        sort: Column::from_id(sort)?,
        ascending: ascending == "1",
        group_by: GroupBy::from_id(group)?,
        custom_name: (!name.is_empty()).then(|| name.to_string()),
        locked: locked == "1",
        address_locked: address_locked == "1",
        active: active == "1",
    })
}

fn flag(value: bool) -> String {
    if value { "1" } else { "0" }.to_string()
}

/// Tira TAB e quebra de linha (estragariam o arquivo).
fn clean(text: &str) -> String {
    text.replace(['\t', '\n'], " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Vec<SavedTab> {
        vec![
            SavedTab {
                location: PathBuf::from("/home/ana"),
                view: ViewMode::Details,
                sort: Column::Name,
                ascending: true,
                group_by: GroupBy::None,
                custom_name: None,
                locked: false,
                address_locked: false,
                active: false,
            },
            SavedTab {
                location: PathBuf::from("/home/ana/Fotos de 2026"),
                view: ViewMode::Thumbnails,
                sort: Column::DateModified,
                ascending: false,
                group_by: GroupBy::Type,
                custom_name: Some("Viagem".into()),
                locked: true,
                address_locked: true,
                active: true,
            },
        ]
    }

    #[test]
    fn vai_e_volta() {
        let tabs = sample();
        assert_eq!(parse(&to_text(&tabs)), tabs);
    }

    #[test]
    fn linhas_estragadas_sao_puladas() {
        let text = format!(
            "lixo\n{}1\tnada\tname\t1\tnone\t0\t0\t\t/x\n",
            to_text(&sample()[..1])
        );
        let tabs = parse(&text);
        assert_eq!(tabs.len(), 1);
        assert_eq!(tabs[0].location, PathBuf::from("/home/ana"));
    }

    #[test]
    fn nome_com_tab_nao_estraga() {
        let mut tabs = sample();
        tabs[1].custom_name = Some("a\tb".into());
        assert_eq!(parse(&to_text(&tabs))[1].custom_name.as_deref(), Some("a b"));
    }

    #[test]
    fn grava_e_le_o_arquivo() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clover/files-tabs");
        save(&path, &sample()).unwrap();
        assert_eq!(load(&path), sample());
        assert!(load(&dir.path().join("nada")).is_empty());
    }
}
