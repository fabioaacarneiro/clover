//! A grade de células do terminal: as linhas visíveis e o histórico (as linhas que
//! saíram por cima). Só operações simples sobre linhas e células; quem decide
//! quando usá-las é o [`crate::terminal::Terminal`].
//!
//! Linhas e colunas contam a partir de 0, de cima para baixo e da esquerda para a
//! direita. Faixas de linhas (`top..=bottom`) incluem as duas pontas, como a região
//! de rolagem do terminal.

use std::collections::VecDeque;

use crate::cell::{Cell, Style};

/// Uma linha da grade.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub cells: Vec<Cell>,
    /// A linha continua na de baixo (o texto passou da última coluna). Serve para a
    /// seleção copiar o texto sem quebras falsas.
    pub wrapped: bool,
}

impl Line {
    pub fn new(cols: usize, blank: Cell) -> Line {
        Line {
            cells: vec![blank; cols],
            wrapped: false,
        }
    }

    /// O texto da linha, sem os espaços do fim.
    pub fn text(&self) -> String {
        let mut text = String::new();
        for cell in &self.cells {
            if cell.width > 0 {
                text.push(cell.c);
            }
        }
        text.trim_end().to_string()
    }
}

pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    /// As linhas visíveis (sempre `rows` linhas de `cols` células).
    pub lines: Vec<Line>,
    /// As linhas que saíram por cima, a mais antiga primeiro.
    pub history: VecDeque<Line>,
    /// Quantas linhas o histórico guarda (0 = nenhuma, como na tela alternativa).
    pub max_history: usize,
}

impl Grid {
    pub fn new(cols: usize, rows: usize, max_history: usize) -> Grid {
        let cols = cols.max(1);
        let rows = rows.max(1);
        Grid {
            cols,
            rows,
            lines: vec![Line::new(cols, Cell::default()); rows],
            history: VecDeque::new(),
            max_history,
        }
    }

    pub fn cell(&self, row: usize, col: usize) -> &Cell {
        &self.lines[row].cells[col]
    }

    pub fn cell_mut(&mut self, row: usize, col: usize) -> &mut Cell {
        &mut self.lines[row].cells[col]
    }

    /// A linha que aparece na posição `row` da tela quando a vista está `offset`
    /// linhas para cima no histórico (0 = a tela normal).
    pub fn view_line(&self, row: usize, offset: usize) -> &Line {
        let offset = offset.min(self.history.len());
        let index = self.history.len() - offset + row;
        if index < self.history.len() {
            &self.history[index]
        } else {
            &self.lines[index - self.history.len()]
        }
    }

    /// Guarda uma linha que saiu por cima no histórico.
    fn push_history(&mut self, line: Line) {
        if self.max_history == 0 {
            return;
        }
        if self.history.len() >= self.max_history {
            self.history.pop_front();
        }
        self.history.push_back(line);
    }

    /// Sobe as linhas `top..=bottom` em `n`: as de cima somem (vão para o histórico
    /// se a região começa no topo da tela) e entram linhas em branco embaixo.
    pub fn scroll_up(&mut self, top: usize, bottom: usize, n: usize, blank: Style) {
        let n = n.min(bottom + 1 - top);
        for _ in 0..n {
            let line = self.lines.remove(top);
            if top == 0 {
                self.push_history(line);
            }
            self.lines
                .insert(bottom, Line::new(self.cols, Cell::blank(blank)));
        }
    }

    /// Desce as linhas `top..=bottom` em `n`: as de baixo somem e entram linhas em
    /// branco em cima.
    pub fn scroll_down(&mut self, top: usize, bottom: usize, n: usize, blank: Style) {
        let n = n.min(bottom + 1 - top);
        for _ in 0..n {
            self.lines.remove(bottom);
            self.lines.insert(top, Line::new(self.cols, Cell::blank(blank)));
        }
    }

    /// Apaga as colunas `from..to` de uma linha.
    pub fn erase(&mut self, row: usize, from: usize, to: usize, blank: Style) {
        let to = to.min(self.cols);
        for col in from.min(to)..to {
            self.lines[row].cells[col] = Cell::blank(blank);
        }
        if to == self.cols {
            self.lines[row].wrapped = false;
        }
    }

    /// Apaga linhas inteiras (`from..to`).
    pub fn erase_lines(&mut self, from: usize, to: usize, blank: Style) {
        for row in from..to.min(self.rows) {
            self.lines[row] = Line::new(self.cols, Cell::blank(blank));
        }
    }

    /// Abre `n` células em branco na coluna `col`; as da direita andam e as que
    /// passam do fim somem.
    pub fn insert_cells(&mut self, row: usize, col: usize, n: usize, blank: Style) {
        let cells = &mut self.lines[row].cells;
        for _ in 0..n.min(self.cols - col) {
            cells.insert(col, Cell::blank(blank));
            cells.pop();
        }
    }

    /// Tira `n` células da coluna `col`; as da direita andam para a esquerda e
    /// entram brancas no fim.
    pub fn delete_cells(&mut self, row: usize, col: usize, n: usize, blank: Style) {
        let cells = &mut self.lines[row].cells;
        for _ in 0..n.min(self.cols - col) {
            cells.remove(col);
            cells.push(Cell::blank(blank));
        }
    }

    /// Muda o tamanho. As linhas são cortadas ou completadas à direita (sem
    /// rearrumar o texto). Se a tela fica mais baixa, as linhas de cima vão para o
    /// histórico para a linha `keep_row` (a do cursor) continuar visível.
    ///
    /// Devolve quantas linhas subiram (o cursor sobe o mesmo tanto).
    pub fn resize(&mut self, cols: usize, rows: usize, keep_row: usize) -> usize {
        let cols = cols.max(1);
        let rows = rows.max(1);
        for line in self.lines.iter_mut().chain(self.history.iter_mut()) {
            line.cells.resize(cols, Cell::default());
            // Um caractere largo cortado ao meio vira espaço.
            if let Some(last) = line.cells.last_mut()
                && last.width == 2
            {
                *last = Cell::default();
            }
        }
        self.cols = cols;
        let mut moved = 0;
        if rows < self.rows {
            moved = (keep_row + 1).saturating_sub(rows);
            for _ in 0..moved {
                let line = self.lines.remove(0);
                self.push_history(line);
            }
            self.lines.truncate(rows);
        }
        while self.lines.len() < rows {
            self.lines.push(Line::new(cols, Cell::default()));
        }
        self.rows = rows;
        moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Grade com uma letra no começo de cada linha (a, b, c...).
    fn lettered(cols: usize, rows: usize, history: usize) -> Grid {
        let mut grid = Grid::new(cols, rows, history);
        for row in 0..rows {
            grid.cell_mut(row, 0).c = (b'a' + row as u8) as char;
        }
        grid
    }

    fn firsts(grid: &Grid) -> String {
        grid.lines.iter().map(|l| l.cells[0].c).collect()
    }

    #[test]
    fn rolar_para_cima_guarda_historico_so_do_topo() {
        let mut grid = lettered(3, 4, 10);
        grid.scroll_up(0, 3, 1, Style::default());
        assert_eq!(firsts(&grid), "bcd ");
        assert_eq!(grid.history.len(), 1);
        // Região que não começa no topo (barra de status do vim): sem histórico.
        grid.scroll_up(1, 2, 1, Style::default());
        assert_eq!(firsts(&grid), "bd  ");
        assert_eq!(grid.history.len(), 1);
    }

    #[test]
    fn rolar_para_baixo_e_limite_do_historico() {
        let mut grid = lettered(3, 3, 2);
        grid.scroll_down(0, 2, 1, Style::default());
        assert_eq!(firsts(&grid), " ab");
        let mut grid = lettered(3, 3, 2);
        grid.scroll_up(0, 2, 3, Style::default());
        assert_eq!(grid.history.len(), 2);
        assert_eq!(grid.history[0].cells[0].c, 'b');
    }

    #[test]
    fn inserir_e_apagar_celulas() {
        let mut grid = Grid::new(4, 1, 0);
        for (i, c) in "abcd".chars().enumerate() {
            grid.cell_mut(0, i).c = c;
        }
        grid.insert_cells(0, 1, 1, Style::default());
        assert_eq!(grid.lines[0].text(), "a bc");
        grid.delete_cells(0, 0, 2, Style::default());
        assert_eq!(grid.lines[0].text(), "bc");
        grid.erase(0, 0, 1, Style::default());
        assert_eq!(grid.lines[0].text(), " c");
    }

    #[test]
    fn diminuir_altura_mantem_a_linha_do_cursor() {
        let mut grid = lettered(3, 4, 10);
        let moved = grid.resize(2, 2, 3);
        assert_eq!(moved, 2);
        assert_eq!(firsts(&grid), "cd");
        assert_eq!(grid.history.len(), 2);
        assert_eq!(grid.lines[0].cells.len(), 2);
        // Vendo o histórico: a linha 0 com a vista 2 acima é a "a".
        assert_eq!(grid.view_line(0, 2).cells[0].c, 'a');
        assert_eq!(grid.view_line(1, 0).cells[0].c, 'd');
    }
}
