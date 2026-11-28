//! Ligaduras (opção `ligatures` do `terminal.lua`): em fontes como JetBrains Mono e
//! Fira Code, sequências de símbolos (`->`, `=>`, `!=`, `===`, `<=`, `::`, `//`...)
//! viram um desenho só. O terminal desenha célula por célula, o que desfaz essas
//! junções; com a opção ligada, cada trecho de símbolos seguidos (com o mesmo estilo)
//! é desenhado de uma vez pela fonte. Como a fonte é monoespaçada, o desenho continua
//! cabendo nas células.

use std::ops::Range;

use crate::cell::Cell;

/// Os símbolos que costumam formar ligaduras.
const SYMBOLS: &str = "-<>=!&|:/*+.~^%$#?;_@\\[]{}";
/// Trechos maiores são cortados (nenhuma ligadura é tão comprida).
const MAX_RUN: usize = 8;

fn joins(cell: &Cell) -> bool {
    cell.width == 1 && SYMBOLS.contains(cell.c)
}

/// Os trechos (colunas) de 2 ou mais símbolos seguidos com o mesmo estilo.
pub fn runs(cells: &[Cell]) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = 0;
    while start < cells.len() {
        if !joins(&cells[start]) {
            start += 1;
            continue;
        }
        let mut end = start + 1;
        while end < cells.len()
            && end - start < MAX_RUN
            && joins(&cells[end])
            && cells[end].style == cells[start].style
        {
            end += 1;
        }
        if end - start >= 2 {
            found.push(start..end);
        }
        start = end;
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> Vec<Cell> {
        text.chars().map(|c| Cell { c, ..Cell::default() }).collect()
    }

    #[test]
    fn trechos_de_simbolos() {
        assert_eq!(runs(&line("a -> b != c")), [2..4, 7..9]);
        assert_eq!(runs(&line("x = 1")), Vec::<Range<usize>>::new());
        let all = runs(&line("==="));
        assert_eq!(all.len(), 1);
        assert_eq!(all[0], 0..3);
        // Um trecho comprido é cortado em pedaços de no máximo 8.
        assert_eq!(runs(&line("----------")), [0..8, 8..10]);
    }

    #[test]
    fn estilo_diferente_separa() {
        let mut cells = line("->");
        cells[1].style.bold = true;
        assert!(runs(&cells).is_empty());
    }
}
