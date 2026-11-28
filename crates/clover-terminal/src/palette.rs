//! A paleta de 256 cores do xterm: as 16 básicas (configuráveis), um cubo de
//! 6×6×6 cores e 24 tons de cinza.

/// Cores em RGB.
pub type Rgb = (u8, u8, u8);

/// As 16 cores básicas padrão: preto, vermelho, verde, amarelo, azul, magenta,
/// ciano, branco e as versões claras. Escolha própria (não é tema de ninguém),
/// pensada para o fundo preto do clover.
pub const DEFAULT_16: [Rgb; 16] = [
    (0x1E, 0x1E, 0x1E),
    (0xD7, 0x3A, 0x3A),
    (0x3F, 0xB9, 0x50),
    (0xD9, 0xA4, 0x41),
    (0x3B, 0x82, 0xD6),
    (0xB0, 0x5C, 0xC9),
    (0x2E, 0xB0, 0xB8),
    (0xC8, 0xC8, 0xC8),
    (0x6E, 0x6E, 0x6E),
    (0xF0, 0x5D, 0x5D),
    (0x6B, 0xD9, 0x78),
    (0xF2, 0xCD, 0x5C),
    (0x6C, 0xA8, 0xF0),
    (0xD0, 0x86, 0xE6),
    (0x5E, 0xD8, 0xDE),
    (0xF2, 0xF2, 0xF2),
];

/// As cores do terminal: as 16 básicas e as do texto, do fundo e do cursor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Colors {
    pub base: [Rgb; 16],
    pub foreground: Rgb,
    pub background: Rgb,
    pub cursor: Rgb,
}

impl Default for Colors {
    fn default() -> Self {
        Colors {
            base: DEFAULT_16,
            foreground: (0xCC, 0xCC, 0xCC),
            background: (0x0C, 0x0C, 0x0C),
            cursor: (0xCC, 0xCC, 0xCC),
        }
    }
}

/// A cor `index` da paleta de 256, com as 16 primeiras vindas de `base`.
pub fn indexed(index: u8, base: &[Rgb; 16]) -> Rgb {
    match index {
        0..=15 => base[index as usize],
        16..=231 => {
            // O cubo: cada componente vale 0, 95, 135, 175, 215 ou 255.
            let i = index - 16;
            let level = |n: u8| if n == 0 { 0 } else { 55 + n * 40 };
            (level(i / 36), level((i / 6) % 6), level(i % 6))
        }
        232..=255 => {
            let gray = 8 + (index - 232) * 10;
            (gray, gray, gray)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cubo_e_cinzas_como_no_xterm() {
        assert_eq!(indexed(1, &DEFAULT_16), DEFAULT_16[1]);
        assert_eq!(indexed(16, &DEFAULT_16), (0, 0, 0));
        assert_eq!(indexed(196, &DEFAULT_16), (255, 0, 0));
        assert_eq!(indexed(231, &DEFAULT_16), (255, 255, 255));
        assert_eq!(indexed(232, &DEFAULT_16), (8, 8, 8));
        assert_eq!(indexed(255, &DEFAULT_16), (238, 238, 238));
    }
}
