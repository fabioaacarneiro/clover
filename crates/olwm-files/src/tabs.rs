//! As abas de pastas (a linha de abas embaixo da barra de endereço): cada aba lembra
//! a sua pasta e o seu histórico (voltar/avançar).
//!
//! A aba aberta fica nos campos do `Files` (`current`, `back`, `forward`), que o resto
//! do código usa; as outras guardam o estado aqui até voltarem a ser abertas.

use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tab {
    pub current: PathBuf,
    pub back: Vec<PathBuf>,
    pub forward: Vec<PathBuf>,
}

impl Tab {
    pub fn new(current: PathBuf) -> Tab {
        Tab {
            current,
            back: Vec::new(),
            forward: Vec::new(),
        }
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
}
