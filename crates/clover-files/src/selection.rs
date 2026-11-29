//! Os itens escolhidos na lista, como no Explorador: clique escolhe um; Ctrl+clique
//! põe ou tira; Shift+clique escolhe do último clicado até este; Ctrl+A escolhe todos.
//!
//! Guarda os **nomes** (não as posições): depois de recarregar a pasta (um arquivo
//! novo, outro apagado) a escolha continua nos mesmos itens.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    names: Vec<String>,
    /// Onde começa o Shift+clique (o último clique sem Shift).
    anchor: Option<String>,
}

impl Selection {
    pub fn contains(&self, name: &str) -> bool {
        self.names.iter().any(|n| n == name)
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    /// O item principal (Enter abre, F2 renomeia): o último clicado, se ainda estiver
    /// escolhido; senão o primeiro.
    pub fn main(&self) -> Option<&str> {
        let anchor = self.anchor.as_deref().filter(|a| self.contains(a));
        anchor.or(self.names.first().map(String::as_str))
    }

    /// Só este item.
    pub fn set(&mut self, name: &str) {
        self.names = vec![name.to_string()];
        self.anchor = Some(name.to_string());
    }

    pub fn clear(&mut self) {
        self.names.clear();
        self.anchor = None;
    }

    /// Um clique no item `name`. `order` são os nomes na ordem da lista (para o Shift).
    pub fn click(&mut self, order: &[String], name: &str, ctrl: bool, shift: bool) {
        if shift && let Some(range) = self.range(order, name) {
            self.names = range;
            return;
        }
        if ctrl {
            if self.contains(name) {
                self.names.retain(|n| n != name);
            } else {
                self.names.push(name.to_string());
            }
            self.anchor = Some(name.to_string());
            return;
        }
        self.set(name);
    }

    /// Do `anchor` até `name`, na ordem da lista.
    fn range(&self, order: &[String], name: &str) -> Option<Vec<String>> {
        let from = order.iter().position(|n| Some(n) == self.anchor.as_ref())?;
        let to = order.iter().position(|n| n == name)?;
        let (first, last) = (from.min(to), from.max(to));
        Some(order[first..=last].to_vec())
    }

    pub fn select_all(&mut self, order: &[String]) {
        self.names = order.to_vec();
    }

    /// Inverte: os escolhidos saem, os outros entram (Selection → Invert Selection).
    pub fn invert(&mut self, order: &[String]) {
        let inverted: Vec<String> = order.iter().filter(|n| !self.contains(n)).cloned().collect();
        self.names = inverted;
        self.anchor = None;
    }

    /// Põe (ou tira, `add = false`) os nomes de `chosen` na escolha (Wildcard Select,
    /// Select All Of Same Type).
    pub fn change_many(&mut self, chosen: &[String], add: bool) {
        for name in chosen {
            let there = self.contains(name);
            if add && !there {
                self.names.push(name.clone());
            } else if !add && there {
                self.names.retain(|n| n != name);
            }
        }
    }

    /// Tira os que não existem mais (depois de recarregar a pasta).
    pub fn keep_only(&mut self, order: &[String]) {
        self.names.retain(|n| order.contains(n));
    }

    /// Os nomes escolhidos, na ordem da lista.
    pub fn names_in(&self, order: &[String]) -> Vec<String> {
        order.iter().filter(|n| self.contains(n)).cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inverter_e_muitos_de_uma_vez() {
        let order = order();
        let mut selection = Selection::default();
        selection.click(&order, &order[0], false, false);
        selection.invert(&order);
        assert_eq!(selection.names_in(&order), order[1..].to_vec());
        selection.change_many(&[order[0].clone()], true);
        assert_eq!(selection.len(), order.len());
        selection.change_many(&order[1..], false);
        assert_eq!(selection.names_in(&order), vec![order[0].clone()]);
    }

    fn order() -> Vec<String> {
        ["a", "b", "c", "d"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn clique_ctrl_e_shift() {
        let order = order();
        let mut s = Selection::default();
        s.click(&order, "b", false, false);
        assert_eq!(s.names_in(&order), ["b"]);
        s.click(&order, "d", false, true);
        assert_eq!(s.names_in(&order), ["b", "c", "d"]);
        // Shift de novo, para cima: continua a partir do mesmo começo.
        s.click(&order, "a", false, true);
        assert_eq!(s.names_in(&order), ["a", "b"]);
        s.click(&order, "d", true, false);
        assert_eq!(s.names_in(&order), ["a", "b", "d"]);
        s.click(&order, "a", true, false);
        assert_eq!(s.names_in(&order), ["b", "d"]);
        assert_eq!(s.main(), Some("b"));
        s.click(&order, "c", false, false);
        assert_eq!(s.names_in(&order), ["c"]);
    }

    #[test]
    fn todos_e_recarregar() {
        let mut order = order();
        let mut s = Selection::default();
        s.select_all(&order);
        assert_eq!(s.len(), 4);
        order.retain(|n| n != "c");
        s.keep_only(&order);
        assert_eq!(s.names_in(&order), ["a", "b", "d"]);
        s.clear();
        assert!(s.is_empty() && s.main().is_none());
    }
}
