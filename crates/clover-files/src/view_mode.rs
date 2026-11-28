//! Os modos de visão da lista (os seis do Explorer++), o tamanho das células de cada
//! um e como as setas andam pela grade. Sem desenho (testado).

use clover_ui::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ViewMode {
    /// Miniaturas grandes das fotos (os outros itens, o ícone grande).
    Thumbnails,
    /// Ícone médio com nome, tipo e tamanho ao lado.
    Tiles,
    /// Ícone de 32 com o nome embaixo.
    Icons,
    /// Ícone pequeno com o nome ao lado, em linhas.
    SmallIcons,
    /// Ícone pequeno com o nome, em colunas (de cima para baixo).
    List,
    /// Uma linha por item, com colunas.
    Details,
}

impl ViewMode {
    pub const ALL: [ViewMode; 6] = [
        ViewMode::Thumbnails,
        ViewMode::Tiles,
        ViewMode::Icons,
        ViewMode::SmallIcons,
        ViewMode::List,
        ViewMode::Details,
    ];

    pub fn label(self) -> &'static str {
        match self {
            ViewMode::Thumbnails => "Thumbnails",
            ViewMode::Tiles => "Tiles",
            ViewMode::Icons => "Icons",
            ViewMode::SmallIcons => "Small Icons",
            ViewMode::List => "List",
            ViewMode::Details => "Details",
        }
    }

    /// O nome usado nos comandos (`view.mode.tiles`).
    pub fn id(self) -> &'static str {
        match self {
            ViewMode::Thumbnails => "thumbnails",
            ViewMode::Tiles => "tiles",
            ViewMode::Icons => "icons",
            ViewMode::SmallIcons => "small_icons",
            ViewMode::List => "list",
            ViewMode::Details => "details",
        }
    }

    pub fn from_id(id: &str) -> Option<ViewMode> {
        ViewMode::ALL.into_iter().find(|m| m.id() == id)
    }

    /// O próximo modo (o botão "Views" da barra anda em volta).
    pub fn next(self) -> ViewMode {
        let index = ViewMode::ALL.iter().position(|m| *m == self).unwrap_or(0);
        ViewMode::ALL[(index + 1) % ViewMode::ALL.len()]
    }

    /// Largura e altura de cada célula (pontos). Details não usa (uma linha inteira).
    pub fn cell_size(self) -> (f32, f32) {
        match self {
            ViewMode::Thumbnails => (128.0, 140.0),
            ViewMode::Tiles => (260.0, 64.0),
            ViewMode::Icons => (96.0, 78.0),
            ViewMode::SmallIcons => (220.0, 22.0),
            ViewMode::List => (240.0, 22.0),
            ViewMode::Details => (0.0, 22.0),
        }
    }

    /// O tamanho do ícone (pontos).
    pub fn icon_size(self) -> f32 {
        match self {
            ViewMode::Thumbnails => 96.0,
            ViewMode::Tiles => 48.0,
            ViewMode::Icons => 32.0,
            _ => 16.0,
        }
    }

    /// Os itens correm em colunas (de cima para baixo) em vez de linhas.
    pub fn flows_in_columns(self) -> bool {
        self == ViewMode::List
    }
}

/// Quantas células cabem numa linha (modos em grade) com `width` pontos.
pub fn cells_per_line(width: f32, cell_width: f32) -> usize {
    if cell_width <= 0.0 {
        return 1;
    }
    ((width / cell_width).floor() as usize).max(1)
}

/// Para onde a escolha vai com uma seta. `per_line`: quantos itens numa linha (nos
/// modos em grade) ou numa coluna (na lista em colunas, `in_columns`). Fica no lugar
/// se a seta sairia da lista.
pub fn move_index(index: usize, key: Key, per_line: usize, in_columns: bool, count: usize) -> usize {
    if count == 0 {
        return 0;
    }
    let last = count - 1;
    let per_line = per_line.max(1);
    // Na lista em colunas, cima/baixo andam um e esquerda/direita pulam uma coluna;
    // nas grades, ao contrário.
    let (one_back, one_forward, line_back, line_forward) = if in_columns {
        (Key::Up, Key::Down, Key::Left, Key::Right)
    } else {
        (Key::Left, Key::Right, Key::Up, Key::Down)
    };
    match key {
        k if k == one_back => index.saturating_sub(1),
        k if k == one_forward => (index + 1).min(last),
        k if k == line_back && index >= per_line => index - per_line,
        k if k == line_forward && index + per_line <= last => index + per_line,
        Key::Home => 0,
        Key::End => last,
        _ => index,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modos_e_nomes() {
        assert_eq!(ViewMode::Details.next(), ViewMode::Thumbnails);
        assert_eq!(ViewMode::Icons.next(), ViewMode::SmallIcons);
        assert_eq!(ViewMode::from_id("small_icons"), Some(ViewMode::SmallIcons));
        assert_eq!(cells_per_line(500.0, 96.0), 5);
        assert_eq!(cells_per_line(50.0, 96.0), 1);
    }

    #[test]
    fn setas_na_grade_e_nas_colunas() {
        // Grade de 4 por linha, 10 itens.
        assert_eq!(move_index(5, Key::Right, 4, false, 10), 6);
        assert_eq!(move_index(5, Key::Down, 4, false, 10), 9);
        assert_eq!(move_index(7, Key::Down, 4, false, 10), 7);
        assert_eq!(move_index(5, Key::Up, 4, false, 10), 1);
        assert_eq!(move_index(1, Key::Up, 4, false, 10), 1);
        assert_eq!(move_index(9, Key::Right, 4, false, 10), 9);
        assert_eq!(move_index(4, Key::End, 4, false, 10), 9);
        // Lista em colunas de 3: direita pula uma coluna, baixo anda um.
        assert_eq!(move_index(1, Key::Right, 3, true, 10), 4);
        assert_eq!(move_index(1, Key::Down, 3, true, 10), 2);
        assert_eq!(move_index(1, Key::Left, 3, true, 10), 1);
    }
}
