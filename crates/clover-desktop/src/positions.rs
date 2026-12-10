//! Onde o usuário pôs cada ícone: o arquivo `desktop-icons.txt`, ao lado do
//! `config.lua`.
//!
//! Uma linha por ícone, separada por TAB:
//! - `nome<TAB>coluna<TAB>linha` — numa célula da grade;
//! - `nome<TAB>x<TAB>y<TAB>pt` — num ponto exato (com "Align icons to grid" desligado).
//!
//! Linhas estragadas são ignoradas. A gravação vai para um arquivo temporário que
//! depois é renomeado: quem lê nunca vê o arquivo pela metade.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::grid::Cell;

/// O lugar de um ícone.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot {
    Cell(Cell),
    /// O canto de cima à esquerda da célula, em pontos do monitor.
    Point(f32, f32),
}

/// O lugar de cada ícone, pelo nome do arquivo.
pub type Positions = BTreeMap<String, Spot>;

/// O arquivo das posições (ao lado do `config.lua`).
pub fn positions_path() -> Option<PathBuf> {
    let config = clover_config::Config::default_path()?;
    Some(config.with_file_name("desktop-icons.txt"))
}

/// Lê o texto do arquivo.
pub fn parse(text: &str) -> Positions {
    let mut out = Positions::new();
    for line in text.lines() {
        if let Some((name, spot)) = parse_line(line) {
            out.insert(name, spot);
        }
    }
    out
}

fn parse_line(line: &str) -> Option<(String, Spot)> {
    let fields: Vec<&str> = line.split('\t').collect();
    match fields.as_slice() {
        [name, column, row] if !name.is_empty() => {
            let cell = Cell::new(column.parse().ok()?, row.parse().ok()?);
            Some((name.to_string(), Spot::Cell(cell)))
        }
        [name, x, y, "pt"] if !name.is_empty() => {
            let (x, y): (f32, f32) = (x.parse().ok()?, y.parse().ok()?);
            if !x.is_finite() || !y.is_finite() {
                return None;
            }
            Some((name.to_string(), Spot::Point(x, y)))
        }
        _ => None,
    }
}

/// O texto do arquivo. Nomes com TAB ou quebra de linha não cabem no formato e
/// ficam de fora (o ícone volta para a primeira célula livre).
pub fn to_text(positions: &Positions) -> String {
    let mut out = String::new();
    for (name, spot) in positions {
        if name.contains(['\t', '\n']) {
            continue;
        }
        let line = match spot {
            Spot::Cell(cell) => format!("{name}\t{}\t{}\n", cell.column, cell.row),
            Spot::Point(x, y) => format!("{name}\t{x}\t{y}\tpt\n"),
        };
        out.push_str(&line);
    }
    out
}

/// Lê o arquivo (sem ele, nenhuma posição).
pub fn load(path: &Path) -> Positions {
    parse(&std::fs::read_to_string(path).unwrap_or_default())
}

/// Grava o arquivo de uma vez (temporário + renomear).
pub fn save(path: &Path, positions: &Positions) -> std::io::Result<()> {
    let temporary = path.with_extension("txt.tmp");
    std::fs::write(&temporary, to_text(positions))?;
    std::fs::rename(&temporary, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vai_e_volta() {
        let mut positions = Positions::new();
        positions.insert("notes.txt".into(), Spot::Cell(Cell::new(2, 0)));
        positions.insert("My Folder".into(), Spot::Point(310.5, 42.0));
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("desktop-icons.txt");
        save(&path, &positions).unwrap();
        assert_eq!(load(&path), positions);
        assert!(!dir.path().join("desktop-icons.txt.tmp").exists());
    }

    #[test]
    fn linha_estragada_e_ignorada() {
        let text = "ok.txt\t1\t2\nsem campos\nruim\tx\t2\n\t3\t4\nponto\t1.5\t2\tpt\nnan\tNaN\t2\tpt\n";
        let positions = parse(text);
        assert_eq!(positions.len(), 2);
        assert_eq!(positions["ok.txt"], Spot::Cell(Cell::new(1, 2)));
        assert_eq!(positions["ponto"], Spot::Point(1.5, 2.0));
    }

    #[test]
    fn nome_com_tab_fica_de_fora() {
        let mut positions = Positions::new();
        positions.insert("a\tb".into(), Spot::Cell(Cell::new(0, 0)));
        assert_eq!(to_text(&positions), "");
    }

    #[test]
    fn sem_arquivo_nenhuma_posicao() {
        assert!(load(Path::new("/nao/existe/desktop-icons.txt")).is_empty());
    }
}
