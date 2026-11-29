//! Uma aba: cada aba é uma lista de arquivos à parte (como no Explorer++), com o
//! lugar mostrado, o histórico de voltar/avançar, os itens lidos e os escolhidos.

use std::path::PathBuf;

use crate::arrange::GroupBy;
use crate::columns::Column;
use crate::listing::Entry;
use crate::selection::Selection;
use crate::view_mode::ViewMode;

#[derive(Clone, Debug)]
pub struct Tab {
    /// O lugar mostrado (uma pasta ou This PC).
    pub location: PathBuf,
    /// Lugares visitados (para voltar) e os de onde se voltou (para avançar).
    pub back: Vec<PathBuf>,
    pub forward: Vec<PathBuf>,
    /// Os itens do lugar, na ordem da lista.
    pub entries: Vec<Entry>,
    pub selection: Selection,
    /// Como a lista aparece, a ordem e os grupos (cada aba tem os seus, como no
    /// Explorer++).
    pub view: ViewMode,
    pub sort: Column,
    pub ascending: bool,
    pub group_by: GroupBy,
    /// O nome dado pelo usuário (Rename Tab); sem ele, o nome do lugar.
    pub custom_name: Option<String>,
    /// Travada: não fecha (Lock Tab).
    pub locked: bool,
    /// Endereço travado: abrir outra pasta abre uma aba nova (Lock Tab and Address).
    pub address_locked: bool,
    /// View → Filter: só os arquivos que casam aparecem (as pastas ficam sempre).
    pub filter: Option<Filter>,
}

/// Um filtro de nomes por curinga (`*.txt;*.md`).
#[derive(Clone, Debug, PartialEq)]
pub struct Filter {
    pub pattern: String,
    pub case_sensitive: bool,
}

impl Tab {
    /// Uma aba nova em `location` (os itens são lidos por quem cria: `Explorer::load`).
    pub fn new(location: PathBuf) -> Tab {
        Tab {
            location,
            back: Vec::new(),
            forward: Vec::new(),
            entries: Vec::new(),
            selection: Selection::default(),
            view: ViewMode::Details,
            sort: Column::Name,
            ascending: true,
            group_by: GroupBy::None,
            custom_name: None,
            locked: false,
            address_locked: false,
            filter: None,
        }
    }

    /// Os nomes na ordem da lista.
    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    pub fn index_of(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// Os itens escolhidos, na ordem da lista.
    pub fn selected_entries(&self) -> Vec<Entry> {
        let mut chosen = Vec::new();
        for entry in &self.entries {
            if self.selection.contains(&entry.name) {
                chosen.push(entry.clone());
            }
        }
        chosen
    }

    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected_entries().into_iter().map(|e| e.path).collect()
    }

    /// O item principal da escolha (o do Enter e do F2).
    pub fn main_index(&self) -> Option<usize> {
        self.selection.main().and_then(|name| self.index_of(name))
    }
}

/// Qual aba fica aberta depois de fechar a `closed` (com `active` aberta e `count`
/// abas antes de fechar). O número já conta a lista sem a aba fechada.
pub fn active_after_close(active: usize, closed: usize, count: usize) -> usize {
    if closed < active {
        // Uma aba à esquerda saiu: a aberta anda uma casa.
        active - 1
    } else if closed == active {
        // Fechou a aberta: fica a da direita (ou a da esquerda, se era a última).
        active.min(count.saturating_sub(2))
    } else {
        active
    }
}

/// Qual aba fica aberta depois de levar a aba `from` para o lugar `to` (arrastando),
/// com `active` aberta antes.
pub fn active_after_move(active: usize, from: usize, to: usize) -> usize {
    if active == from {
        // A aberta é a que andou.
        to
    } else if from < active && active <= to {
        // Uma aba da esquerda passou para depois dela: ela anda uma casa para trás.
        active - 1
    } else if to <= active && active < from {
        // Uma aba da direita passou para antes dela: anda uma casa para frente.
        active + 1
    } else {
        active
    }
}

/// "Close Other Tabs" (ou "Close Tabs to the Right", `only_right`) a partir da aba
/// `keep`: quais abas ficam (índices, na ordem) e qual fica aberta depois. As
/// travadas (`locked`) nunca fecham; a `keep` fica aberta.
pub fn tabs_after_closing_others(locked: &[bool], keep: usize, only_right: bool) -> (Vec<usize>, usize) {
    let mut kept = Vec::new();
    let mut new_active = 0;
    for (index, &is_locked) in locked.iter().enumerate() {
        let spare = index == keep || (only_right && index < keep) || is_locked;
        if spare {
            if index == keep {
                new_active = kept.len();
            }
            kept.push(index);
        }
    }
    (kept, new_active)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fechar_abas() {
        // Abas 0 1 2, aberta a 1.
        assert_eq!(active_after_close(1, 0, 3), 0);
        assert_eq!(active_after_close(1, 1, 3), 1);
        assert_eq!(active_after_close(1, 2, 3), 1);
        // Fechar a última, aberta: fica a anterior.
        assert_eq!(active_after_close(2, 2, 3), 1);
        assert_eq!(active_after_close(0, 0, 2), 0);
    }

    #[test]
    fn fechar_as_outras() {
        // Abas 0..4, a 1 travada; menu na 3.
        let locked = [false, true, false, false, false];
        assert_eq!(tabs_after_closing_others(&locked, 3, false), (vec![1, 3], 1));
        // Só as da direita: a 4 sai, as da esquerda ficam.
        assert_eq!(tabs_after_closing_others(&locked, 3, true), (vec![0, 1, 2, 3], 3));
        // Uma aba só.
        assert_eq!(tabs_after_closing_others(&[false], 0, false), (vec![0], 0));
    }

    #[test]
    fn mover_abas() {
        // Abas 0 1 2 3, aberta a 1.
        assert_eq!(active_after_move(1, 1, 3), 3);
        assert_eq!(active_after_move(1, 0, 2), 0);
        assert_eq!(active_after_move(1, 3, 0), 2);
        assert_eq!(active_after_move(1, 2, 3), 1);
    }

    #[test]
    fn escolhidos_na_ordem_da_lista() {
        let entry = |name: &str| Entry {
            name: name.into(),
            path: PathBuf::from("/x").join(name),
            ..Entry::default()
        };
        let mut tab = Tab::new(PathBuf::from("/x"));
        tab.entries = vec![entry("a"), entry("b"), entry("c")];
        tab.selection.click(&tab.names(), "c", false, false);
        tab.selection.click(&tab.names(), "a", true, false);
        let names: Vec<String> = tab.selected_entries().into_iter().map(|e| e.name).collect();
        assert_eq!(names, ["a", "c"]);
        assert_eq!(tab.main_index(), Some(0));
        assert_eq!(tab.selected_paths()[1], PathBuf::from("/x/c"));
    }
}
