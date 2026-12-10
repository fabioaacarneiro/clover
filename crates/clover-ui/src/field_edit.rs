//! O cursor e a seleção de um campo de texto de uma linha, sem tela (testável).
//!
//! As posições contam **letras** (`char`), não bytes: a posição 0 fica antes da
//! primeira letra e `len` depois da última. A seleção vai da âncora (`anchor`, onde
//! começou) até o cursor (`cursor`, onde está agora); âncora = cursor é "sem seleção".
//!
//! O `edit_field` (`widgets.rs`) lê as teclas e o mouse e chama estas funções.

/// O cursor e a seleção de um campo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FieldCursor {
    pub cursor: usize,
    pub anchor: usize,
}

/// Quantas letras há em `value`.
pub fn char_count(value: &str) -> usize {
    value.chars().count()
}

/// A posição em bytes da letra `index` (para cortar o texto).
fn byte_at(value: &str, index: usize) -> usize {
    value
        .char_indices()
        .nth(index)
        .map_or(value.len(), |(byte, _)| byte)
}

impl FieldCursor {
    /// O cursor no fim do texto, sem seleção (o campo acabou de ganhar o foco).
    pub fn at_end(value: &str) -> FieldCursor {
        let end = char_count(value);
        FieldCursor {
            cursor: end,
            anchor: end,
        }
    }

    /// O texto pode ter mudado por fora (o app limpou o campo): cursor e âncora
    /// voltam para dentro dele.
    pub fn clamp(&mut self, value: &str) {
        let len = char_count(value);
        self.cursor = self.cursor.min(len);
        self.anchor = self.anchor.min(len);
    }

    /// O trecho selecionado (`início`, `fim`), ou `None` sem seleção.
    pub fn selection(&self) -> Option<(usize, usize)> {
        if self.cursor == self.anchor {
            return None;
        }
        Some((self.cursor.min(self.anchor), self.cursor.max(self.anchor)))
    }

    /// O texto selecionado (`None` sem seleção).
    pub fn selected_text(&self, value: &str) -> Option<String> {
        let (start, end) = self.selection()?;
        Some(value[byte_at(value, start)..byte_at(value, end)].to_string())
    }

    /// Apaga o trecho selecionado (o cursor fica no início dele). Devolve se apagou.
    fn delete_selection(&mut self, value: &mut String) -> bool {
        let Some((start, end)) = self.selection() else {
            return false;
        };
        value.replace_range(byte_at(value, start)..byte_at(value, end), "");
        self.cursor = start;
        self.anchor = start;
        true
    }

    /// Escreve `text` no cursor, no lugar da seleção. Letras de controle (quebra de
    /// linha, tab) não entram: o campo é de uma linha.
    pub fn insert(&mut self, value: &mut String, text: &str) {
        let clean: String = text.chars().filter(|c| !c.is_control()).collect();
        self.delete_selection(value);
        let at = byte_at(value, self.cursor);
        value.insert_str(at, &clean);
        self.cursor += char_count(&clean);
        self.anchor = self.cursor;
    }

    /// BackSpace: apaga a seleção ou a letra antes do cursor. Devolve se mudou.
    pub fn backspace(&mut self, value: &mut String) -> bool {
        if self.delete_selection(value) {
            return true;
        }
        if self.cursor == 0 {
            return false;
        }
        self.cursor -= 1;
        self.anchor = self.cursor;
        let start = byte_at(value, self.cursor);
        value.replace_range(start..byte_at(value, self.cursor + 1), "");
        true
    }

    /// Delete: apaga a seleção ou a letra depois do cursor. Devolve se mudou.
    pub fn delete(&mut self, value: &mut String) -> bool {
        if self.delete_selection(value) {
            return true;
        }
        if self.cursor >= char_count(value) {
            return false;
        }
        let start = byte_at(value, self.cursor);
        value.replace_range(start..byte_at(value, self.cursor + 1), "");
        true
    }

    /// Leva o cursor a `position`. Com `extend` (Shift segurado ou arrastando o
    /// mouse) a âncora fica onde estava e a seleção cresce; sem, a seleção some.
    pub fn move_to(&mut self, position: usize, extend: bool) {
        self.cursor = position;
        if !extend {
            self.anchor = position;
        }
    }

    /// Seta para a esquerda. Sem Shift e com seleção, vai para o início dela (como no
    /// Windows).
    pub fn left(&mut self, extend: bool) {
        match self.selection() {
            Some((start, _)) if !extend => self.move_to(start, false),
            _ => self.move_to(self.cursor.saturating_sub(1), extend),
        }
    }

    /// Seta para a direita. Sem Shift e com seleção, vai para o fim dela.
    pub fn right(&mut self, value: &str, extend: bool) {
        match self.selection() {
            Some((_, end)) if !extend => self.move_to(end, false),
            _ => self.move_to((self.cursor + 1).min(char_count(value)), extend),
        }
    }

    /// Ctrl+A: seleciona tudo.
    pub fn select_all(&mut self, value: &str) {
        self.anchor = 0;
        self.cursor = char_count(value);
    }
}

/// A posição de letra mais perto de `x`. `edges` são as bordas entre as letras, da
/// esquerda para a direita (`edges[0]` = antes da primeira letra = 0,
/// `edges[i]` = largura das `i` primeiras letras).
pub fn index_at_x(edges: &[f32], x: f32) -> usize {
    let mut best = 0;
    for (index, edge) in edges.iter().enumerate() {
        if (edge - x).abs() < (edges[best] - x).abs() {
            best = index;
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(cursor: usize, anchor: usize) -> FieldCursor {
        FieldCursor { cursor, anchor }
    }

    #[test]
    fn escreve_no_cursor_e_no_lugar_da_selecao() {
        let mut value = String::from("helo");
        let mut c = at(3, 3);
        c.insert(&mut value, "l");
        assert_eq!((value.as_str(), c.cursor), ("hello", 4));
        // "ell" selecionado vira "EY".
        let mut c = at(1, 4);
        c.insert(&mut value, "EY");
        assert_eq!((value.as_str(), c), ("hEYo", at(3, 3)));
        // Quebra de linha não entra.
        c.insert(&mut value, "a\nb");
        assert_eq!(value, "hEYabo");
    }

    #[test]
    fn apagar_dos_dois_lados() {
        let mut value = String::from("abc");
        let mut c = at(1, 1);
        assert!(c.backspace(&mut value));
        assert_eq!((value.as_str(), c.cursor), ("bc", 0));
        assert!(!c.backspace(&mut value));
        assert!(c.delete(&mut value));
        assert_eq!(value, "c");
        let mut c = at(1, 1);
        assert!(!c.delete(&mut value));
        // Com seleção, apaga só ela.
        let mut value = String::from("abcdef");
        let mut c = at(4, 1);
        assert!(c.backspace(&mut value));
        assert_eq!((value.as_str(), c), ("aef", at(1, 1)));
    }

    #[test]
    fn letras_acentuadas_contam_como_uma() {
        let mut value = String::from("açúcar");
        let mut c = FieldCursor::at_end(&value);
        assert_eq!(c.cursor, 6);
        c.move_to(1, false);
        c.move_to(3, true);
        assert_eq!(c.selected_text(&value).as_deref(), Some("çú"));
        c.backspace(&mut value);
        assert_eq!(value, "acar");
    }

    #[test]
    fn setas_com_e_sem_shift() {
        let value = "hello";
        let mut c = at(5, 5);
        c.left(true);
        c.left(true);
        assert_eq!(c.selected_text(value).as_deref(), Some("lo"));
        // Sem Shift, a seta da esquerda vai para o início da seleção.
        c.left(false);
        assert_eq!(c, at(3, 3));
        c.right(value, true);
        c.right(value, false);
        assert_eq!(c, at(4, 4));
        c.right(value, false);
        c.right(value, false);
        assert_eq!(c, at(5, 5));
        c.select_all(value);
        assert_eq!(c.selected_text(value).as_deref(), Some("hello"));
    }

    #[test]
    fn texto_mudado_por_fora() {
        let mut c = at(8, 2);
        c.clamp("abc");
        assert_eq!(c, at(3, 2));
    }

    #[test]
    fn clique_na_letra_mais_perto() {
        // Três letras de 10 pontos.
        let edges = [0.0, 10.0, 20.0, 30.0];
        assert_eq!(index_at_x(&edges, -5.0), 0);
        assert_eq!(index_at_x(&edges, 4.0), 0);
        assert_eq!(index_at_x(&edges, 6.0), 1);
        assert_eq!(index_at_x(&edges, 26.0), 3);
        assert_eq!(index_at_x(&edges, 500.0), 3);
    }
}
