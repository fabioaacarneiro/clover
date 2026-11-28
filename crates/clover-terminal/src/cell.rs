//! Uma célula da tela do terminal: o caractere e o jeito de desenhá-lo (cores,
//! negrito, sublinhado...).

/// Cor de uma célula. As cores com número vêm da paleta (configurável no
/// `terminal.lua`); `Default` é a cor normal do texto ou do fundo.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Color {
    #[default]
    Default,
    /// Uma das 256 cores da paleta (0–15: as 16 básicas).
    Indexed(u8),
    /// Cor exata (24 bits), como o nvim usa com `termguicolors`.
    Rgb(u8, u8, u8),
}

/// Atributos de desenho. O "lápis" do terminal tem um destes, e cada caractere
/// escrito copia o lápis para a sua célula.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Style {
    pub fg: Color,
    pub bg: Color,
    pub bold: bool,
    /// Cor mais apagada (SGR 2).
    pub dim: bool,
    pub italic: bool,
    pub underline: bool,
    /// Troca a cor do texto pela do fundo (SGR 7).
    pub inverse: bool,
    /// Texto escondido (SGR 8, usado para senhas).
    pub hidden: bool,
    pub strikethrough: bool,
}

/// Uma célula da grade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cell {
    pub c: char,
    pub style: Style,
    /// Colunas que o caractere ocupa: 1 ou 2. As células que sobram à direita de um
    /// caractere largo têm largura 0 (não se desenha nada nelas).
    pub width: u8,
}

impl Default for Cell {
    fn default() -> Self {
        Cell {
            c: ' ',
            style: Style::default(),
            width: 1,
        }
    }
}

impl Cell {
    /// Célula vazia, mas com o fundo do lápis (apagar usa a cor de fundo atual).
    pub fn blank(style: Style) -> Cell {
        Cell {
            c: ' ',
            style: Style {
                bg: style.bg,
                ..Style::default()
            },
            width: 1,
        }
    }
}
