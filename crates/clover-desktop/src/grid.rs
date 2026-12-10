//! A grade dos ícones da área de trabalho (só contas, sem tela; testado).
//!
//! Como no Windows 10, os ícones ficam em células do mesmo tamanho, que enchem de
//! cima para baixo e da esquerda para a direita (primeiro a coluna 0 inteira, depois
//! a 1...). O tamanho da célula vem do tamanho do ícone (`desktop.icon_size`).

use std::collections::HashSet;
use std::time::SystemTime;

use clover_ui::Rect;

use crate::positions::{Positions, Spot};

/// O tamanho dos ícones (View > Large/Medium/Small icons).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconSize {
    Large,
    Medium,
    Small,
}

impl IconSize {
    /// Lê o valor do `config.lua` (`"large"`, `"medium"`, `"small"`); o resto vira médio.
    pub fn from_name(name: &str) -> IconSize {
        match name {
            "large" => IconSize::Large,
            "small" => IconSize::Small,
            _ => IconSize::Medium,
        }
    }

    /// O nome gravado no `settings.lua`.
    pub fn name(self) -> &'static str {
        match self {
            IconSize::Large => "large",
            IconSize::Medium => "medium",
            IconSize::Small => "small",
        }
    }

    /// O lado do ícone (pontos).
    pub fn icon(self) -> f32 {
        match self {
            IconSize::Large => 96.0,
            IconSize::Medium => 48.0,
            IconSize::Small => 32.0,
        }
    }

    /// Largura e altura de uma célula (pontos): o ícone, o nome em até 2 linhas e a folga.
    pub fn cell(self) -> (f32, f32) {
        match self {
            IconSize::Large => (120.0, 140.0),
            IconSize::Medium => (76.0, 100.0),
            IconSize::Small => (76.0, 70.0),
        }
    }
}

/// Uma célula da grade: coluna (da esquerda para a direita) e linha (de cima para baixo).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Cell {
    pub column: u32,
    pub row: u32,
}

impl Cell {
    pub fn new(column: u32, row: u32) -> Cell {
        Cell { column, row }
    }
}

/// A grade de um monitor: onde começa, o tamanho das células e quantas cabem.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub x: f32,
    pub y: f32,
    pub cell_w: f32,
    pub cell_h: f32,
    pub columns: u32,
    pub rows: u32,
}

impl Grid {
    /// A grade que cabe em `area` (a parte livre do monitor, fora do painel).
    pub fn new(area: Rect, size: IconSize) -> Grid {
        let (cell_w, cell_h) = size.cell();
        let columns = (area.w / cell_w).floor().max(1.0) as u32;
        let rows = (area.h / cell_h).floor().max(1.0) as u32;
        Grid {
            x: area.x,
            y: area.y,
            cell_w,
            cell_h,
            columns,
            rows,
        }
    }

    /// O retângulo de uma célula (pode ficar fora da tela, se a célula não couber).
    pub fn cell_rect(&self, cell: Cell) -> Rect {
        Rect::new(
            self.x + cell.column as f32 * self.cell_w,
            self.y + cell.row as f32 * self.cell_h,
            self.cell_w,
            self.cell_h,
        )
    }

    /// A célula que contém o ponto (`None` fora da grade).
    pub fn cell_at(&self, point: (f32, f32)) -> Option<Cell> {
        let column = ((point.0 - self.x) / self.cell_w).floor();
        let row = ((point.1 - self.y) / self.cell_h).floor();
        let inside = column >= 0.0 && row >= 0.0 && column < self.columns as f32 && row < self.rows as f32;
        if !inside {
            return None;
        }
        Some(Cell::new(column as u32, row as u32))
    }

    /// A célula cabe na grade atual.
    pub fn contains(&self, cell: Cell) -> bool {
        cell.column < self.columns && cell.row < self.rows
    }

    /// A primeira célula livre, de cima para baixo e da esquerda para a direita. Com
    /// a grade cheia, continua nas colunas depois da última (fora da tela, como no
    /// Windows).
    pub fn first_free(&self, occupied: &HashSet<Cell>) -> Cell {
        let mut column = 0;
        loop {
            for row in 0..self.rows {
                let cell = Cell::new(column, row);
                if !occupied.contains(&cell) {
                    return cell;
                }
            }
            column += 1;
        }
    }

    /// A célula livre mais perto do ponto (pelo centro da célula). Sem nenhuma livre
    /// na grade, a primeira depois dela.
    pub fn nearest_free(&self, point: (f32, f32), occupied: &HashSet<Cell>) -> Cell {
        let mut best: Option<(f32, Cell)> = None;
        for column in 0..self.columns {
            for row in 0..self.rows {
                let cell = Cell::new(column, row);
                if occupied.contains(&cell) {
                    continue;
                }
                let r = self.cell_rect(cell);
                let dx = r.x + r.w / 2.0 - point.0;
                let dy = r.y + r.h / 2.0 - point.1;
                let distance = dx * dx + dy * dy;
                let closer = best.is_none_or(|(d, _)| distance < d);
                if closer {
                    best = Some((distance, cell));
                }
            }
        }
        match best {
            Some((_, cell)) => cell,
            None => self.first_free(occupied),
        }
    }
}

/// Sort by: a ordem dos ícones.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortBy {
    Name,
    Size,
    Type,
    Modified,
}

impl SortBy {
    /// Lê o valor do `config.lua` (`"name"`, `"size"`, `"type"`, `"modified"`).
    pub fn from_name(name: &str) -> SortBy {
        match name {
            "size" => SortBy::Size,
            "type" => SortBy::Type,
            "modified" => SortBy::Modified,
            _ => SortBy::Name,
        }
    }
}

/// O que a ordenação precisa saber de um ícone.
#[derive(Clone, Debug, Default)]
pub struct SortKey {
    pub name: String,
    pub is_trash: bool,
    pub is_dir: bool,
    pub size: u64,
    /// O tipo (a extensão, em minúsculas).
    pub kind: String,
    pub modified: Option<SystemTime>,
}

/// Os índices de `keys` na ordem de `by`: o Trash sempre primeiro, depois as pastas,
/// depois os arquivos; empate pelo nome (sem diferença de maiúsculas).
pub fn sorted_order(keys: &[SortKey], by: SortBy) -> Vec<usize> {
    let mut order: Vec<usize> = (0..keys.len()).collect();
    order.sort_by(|&a, &b| {
        let (a, b) = (&keys[a], &keys[b]);
        let group = |k: &SortKey| (!k.is_trash, !k.is_dir);
        let by_name = a.name.to_lowercase().cmp(&b.name.to_lowercase());
        let by_choice = match by {
            SortBy::Name => std::cmp::Ordering::Equal,
            SortBy::Size => a.size.cmp(&b.size),
            SortBy::Type => a.kind.cmp(&b.kind),
            SortBy::Modified => a.modified.cmp(&b.modified),
        };
        group(a).cmp(&group(b)).then(by_choice).then(by_name)
    });
    order
}

/// Onde fica cada ícone. `names` vem na ordem de `sorted_order`; quem tem lugar
/// guardado em `saved` (e o lugar ainda está na grade e livre) fica lá, os outros vão
/// para a primeira célula livre, na ordem.
pub fn place(names: &[String], saved: &Positions, grid: &Grid) -> Vec<Spot> {
    let mut spots: Vec<Option<Spot>> = vec![None; names.len()];
    let mut occupied = HashSet::new();
    for (index, name) in names.iter().enumerate() {
        match saved.get(name) {
            Some(Spot::Cell(cell)) if grid.contains(*cell) && !occupied.contains(cell) => {
                occupied.insert(*cell);
                spots[index] = Some(Spot::Cell(*cell));
            }
            Some(Spot::Point(x, y)) => {
                // Um ícone fora da grade ocupa a célula onde está (os outros não vão
                // para baixo dele).
                if let Some(cell) = grid.cell_at((*x, *y)) {
                    occupied.insert(cell);
                }
                spots[index] = Some(Spot::Point(*x, *y));
            }
            _ => {}
        }
    }
    let mut out = Vec::with_capacity(names.len());
    for spot in spots {
        let spot = match spot {
            Some(spot) => spot,
            None => {
                let cell = grid.first_free(&occupied);
                occupied.insert(cell);
                Spot::Cell(cell)
            }
        };
        out.push(spot);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn medium_full_hd() -> Grid {
        // Um monitor 1920×1080 com o painel de 40 embaixo.
        Grid::new(Rect::new(0.0, 0.0, 1920.0, 1040.0), IconSize::Medium)
    }

    #[test]
    fn grade_de_1920_por_1040_em_medio() {
        let grid = medium_full_hd();
        assert_eq!((grid.columns, grid.rows), (25, 10));
        assert_eq!(
            grid.cell_rect(Cell::new(1, 2)),
            Rect::new(76.0, 200.0, 76.0, 100.0)
        );
        assert_eq!(grid.cell_at((80.0, 210.0)), Some(Cell::new(1, 2)));
        assert_eq!(grid.cell_at((1899.0, 999.0)), Some(Cell::new(24, 9)));
        assert_eq!(grid.cell_at((1910.0, 1035.0)), None, "sobra na direita: fora");
        assert_eq!(grid.cell_at((-1.0, 5.0)), None);
    }

    #[test]
    fn tamanhos() {
        assert_eq!(IconSize::from_name("large").cell(), (120.0, 140.0));
        assert_eq!(IconSize::from_name("small").icon(), 32.0);
        assert_eq!(IconSize::from_name("???"), IconSize::Medium);
        assert_eq!(IconSize::Large.name(), "large");
    }

    #[test]
    fn primeira_livre_desce_a_coluna_e_depois_vai_para_a_direita() {
        let grid = Grid::new(Rect::new(0.0, 0.0, 200.0, 300.0), IconSize::Medium);
        assert_eq!((grid.columns, grid.rows), (2, 3));
        let mut occupied = HashSet::new();
        occupied.insert(Cell::new(0, 0));
        assert_eq!(grid.first_free(&occupied), Cell::new(0, 1));
        occupied.extend([Cell::new(0, 1), Cell::new(0, 2)]);
        assert_eq!(grid.first_free(&occupied), Cell::new(1, 0));
        occupied.extend([Cell::new(1, 0), Cell::new(1, 1), Cell::new(1, 2)]);
        assert_eq!(
            grid.first_free(&occupied),
            Cell::new(2, 0),
            "cheia: depois da última"
        );
    }

    #[test]
    fn mais_perto_pula_as_ocupadas() {
        let grid = medium_full_hd();
        let mut occupied = HashSet::new();
        // Solto no meio da célula (3, 2): ela está livre.
        assert_eq!(grid.nearest_free((266.0, 250.0), &occupied), Cell::new(3, 2));
        // Ocupada: a vizinha mais perto do ponto (que está mais para baixo).
        occupied.insert(Cell::new(3, 2));
        assert_eq!(grid.nearest_free((266.0, 290.0), &occupied), Cell::new(3, 3));
    }

    fn key(name: &str, is_dir: bool, size: u64, secs: u64) -> SortKey {
        SortKey {
            name: name.into(),
            is_dir,
            size,
            kind: name
                .rsplit_once('.')
                .map(|(_, e)| e.to_string())
                .unwrap_or_default(),
            modified: Some(SystemTime::UNIX_EPOCH + Duration::from_secs(secs)),
            ..SortKey::default()
        }
    }

    #[test]
    fn ordem_trash_primeiro_depois_pastas() {
        let keys = vec![
            key("b.txt", false, 5, 1),
            key("Zeta", true, 0, 3),
            key("a.png", false, 50, 2),
            SortKey {
                name: "Trash".into(),
                is_trash: true,
                ..SortKey::default()
            },
            key("alpha", true, 0, 4),
        ];
        let names = |order: Vec<usize>| order.iter().map(|&i| keys[i].name.clone()).collect::<Vec<_>>();
        assert_eq!(
            names(sorted_order(&keys, SortBy::Name)),
            ["Trash", "alpha", "Zeta", "a.png", "b.txt"]
        );
        assert_eq!(
            names(sorted_order(&keys, SortBy::Size)),
            ["Trash", "alpha", "Zeta", "b.txt", "a.png"]
        );
        assert_eq!(
            names(sorted_order(&keys, SortBy::Type)),
            ["Trash", "alpha", "Zeta", "a.png", "b.txt"]
        );
        assert_eq!(
            names(sorted_order(&keys, SortBy::Modified)),
            ["Trash", "Zeta", "alpha", "b.txt", "a.png"]
        );
    }

    #[test]
    fn lugares_guardados_e_os_novos_na_primeira_livre() {
        let grid = medium_full_hd();
        let names: Vec<String> = ["Trash", "notes.txt", "Projects", "new.txt"]
            .map(String::from)
            .into();
        let mut saved = Positions::new();
        saved.insert("notes.txt".into(), Spot::Cell(Cell::new(0, 0)));
        saved.insert("Projects".into(), Spot::Cell(Cell::new(40, 0))); // fora da grade
        let spots = place(&names, &saved, &grid);
        assert_eq!(spots[1], Spot::Cell(Cell::new(0, 0)));
        assert_eq!(spots[0], Spot::Cell(Cell::new(0, 1)), "Trash: a primeira livre");
        assert_eq!(spots[2], Spot::Cell(Cell::new(0, 2)), "fora da grade volta");
        assert_eq!(spots[3], Spot::Cell(Cell::new(0, 3)));
    }
}
