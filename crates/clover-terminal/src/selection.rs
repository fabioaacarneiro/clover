//! Seleção de texto com o mouse: de onde o botão foi apertado (`anchor`) até onde
//! ele está (`head`). As linhas são contadas de forma **absoluta**: 0 é a linha mais
//! antiga do histórico, e a tela vem depois dele. Assim a seleção não sai do lugar
//! quando a vista rola pelo histórico.

use crate::grid::Grid;

/// Uma posição na grade: linha absoluta e coluna.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Point {
    pub line: usize,
    pub col: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Point,
    pub head: Point,
}

impl Selection {
    /// Começo e fim, na ordem do texto (o usuário pode arrastar para trás).
    fn ordered(&self) -> (Point, Point) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    /// Apertou e soltou no mesmo lugar: não é seleção.
    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    /// A célula está selecionada? (Seleção como num editor: do começo até o fim,
    /// passando pelas linhas inteiras do meio.)
    pub fn contains(&self, line: usize, col: usize) -> bool {
        let (start, end) = self.ordered();
        let point = Point { line, col };
        start <= point && point <= end
    }

    /// O texto selecionado. Linhas que continuam na de baixo (quebradas por não
    /// caberem) são juntadas; espaços no fim de cada linha somem.
    pub fn text(&self, grid: &Grid) -> String {
        let (start, end) = self.ordered();
        let mut text = String::new();
        for line_index in start.line..=end.line.min(total_lines(grid).saturating_sub(1)) {
            let line = absolute_line(grid, line_index);
            let first = if line_index == start.line { start.col } else { 0 };
            let last = if line_index == end.line {
                end.col
            } else {
                grid.cols - 1
            };
            let mut piece = String::new();
            for cell in line.cells.iter().take(last + 1).skip(first) {
                if cell.width > 0 {
                    piece.push(cell.c);
                }
            }
            let continues = line.wrapped && line_index != end.line;
            if continues {
                text.push_str(&piece);
            } else {
                text.push_str(piece.trim_end());
                if line_index != end.line {
                    text.push('\n');
                }
            }
        }
        text
    }
}

/// Quantas linhas há ao todo (histórico + tela).
pub fn total_lines(grid: &Grid) -> usize {
    grid.history.len() + grid.rows
}

/// A linha absoluta `index` (do histórico ou da tela).
fn absolute_line(grid: &Grid, index: usize) -> &crate::grid::Line {
    if index < grid.history.len() {
        &grid.history[index]
    } else {
        &grid.lines[index - grid.history.len()]
    }
}

/// A linha absoluta que aparece na linha `row` da tela com a vista `scroll` linhas
/// acima no histórico.
pub fn absolute_row(grid: &Grid, row: usize, scroll: usize) -> usize {
    grid.history.len() - scroll.min(grid.history.len()) + row
}

/// Duplo clique: seleciona a palavra (letras, números e `_-./~:@`, para pegar
/// caminhos e endereços inteiros) em volta de `point`.
pub fn word_at(grid: &Grid, point: Point) -> Selection {
    let line = absolute_line(grid, point.line.min(total_lines(grid) - 1));
    let is_word = |col: usize| {
        let c = line.cells[col].c;
        c.is_alphanumeric() || "_-./~:@".contains(c)
    };
    let col = point.col.min(grid.cols - 1);
    if !is_word(col) {
        return Selection {
            anchor: point,
            head: point,
        };
    }
    let mut start = col;
    while start > 0 && is_word(start - 1) {
        start -= 1;
    }
    let mut end = col;
    while end + 1 < grid.cols && is_word(end + 1) {
        end += 1;
    }
    Selection {
        anchor: Point {
            line: point.line,
            col: start,
        },
        head: Point {
            line: point.line,
            col: end,
        },
    }
}

/// O texto que vira a seleção do botão do meio quando o usuário termina de
/// selecionar. `None` = nada selecionado (um clique simples não apaga a seleção que
/// outro app publicou).
pub fn primary_text(selection: Option<Selection>, grid: &Grid) -> Option<String> {
    let selection = selection.filter(|s| !s.is_empty())?;
    let text = selection.text(grid);
    if text.is_empty() { None } else { Some(text) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Terminal;
    use crate::palette::Colors;

    fn point(line: usize, col: usize) -> Point {
        Point { line, col }
    }

    #[test]
    fn texto_de_varias_linhas_e_ao_contrario() {
        let mut t = Terminal::new(10, 3, 100, Colors::default());
        t.feed(b"hello\r\nworld  x\r\nend");
        let selection = Selection {
            anchor: point(1, 2),
            head: point(0, 1),
        };
        assert_eq!(selection.text(t.grid()), "ello\nwor");
        assert!(selection.contains(0, 9));
        assert!(!selection.contains(1, 3));
    }

    #[test]
    fn linha_quebrada_volta_inteira() {
        let mut t = Terminal::new(4, 3, 100, Colors::default());
        t.feed(b"abcdef\r\ng");
        let selection = Selection {
            anchor: point(0, 0),
            head: point(2, 3),
        };
        assert_eq!(selection.text(t.grid()), "abcdef\ng");
    }

    #[test]
    fn linhas_do_historico() {
        let mut t = Terminal::new(5, 2, 100, Colors::default());
        t.feed(b"one\r\ntwo\r\nthree");
        // "one" foi para o histórico: é a linha absoluta 0.
        assert_eq!(absolute_row(t.grid(), 0, 1), 0);
        assert_eq!(absolute_row(t.grid(), 0, 0), 1);
        let selection = Selection {
            anchor: point(0, 0),
            head: point(1, 4),
        };
        assert_eq!(selection.text(t.grid()), "one\ntwo");
    }

    #[test]
    fn palavra_do_duplo_clique() {
        let mut t = Terminal::new(30, 1, 0, Colors::default());
        t.feed(b"cd ~/src/clover now");
        let word = word_at(t.grid(), point(0, 6));
        assert_eq!(word.text(t.grid()), "~/src/clover");
        assert!(word_at(t.grid(), point(0, 2)).is_empty());
    }

    #[test]
    fn selecao_do_botao_do_meio() {
        let mut t = Terminal::new(20, 1, 0, Colors::default());
        t.feed(b"hello world");
        let selected = Selection {
            anchor: point(0, 0),
            head: point(0, 4),
        };
        assert_eq!(primary_text(Some(selected), t.grid()).as_deref(), Some("hello"));
        let click = Selection {
            anchor: point(0, 3),
            head: point(0, 3),
        };
        assert_eq!(primary_text(Some(click), t.grid()), None);
        assert_eq!(primary_text(None, t.grid()), None);
    }
}
