//! Cores no formato `#RRGGBB` ou `#RRGGBBAA` (como no `config.lua`).

use std::fmt;

use serde::Deserialize;

/// Cor RGBA de 8 bits por canal (não pré-multiplicada).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b, a: 255 }
    }

    /// `0xRRGGBB` → cor opaca (prático para as constantes do tema).
    pub const fn hex(v: u32) -> Self {
        Self::rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }

    /// Lê `#RRGGBB`, `#RRGGBBAA`, `#RGB` (o `#` é opcional).
    pub fn parse(s: &str) -> Result<Self, String> {
        let h = s.trim().trim_start_matches('#');
        let byte = |i: usize| u8::from_str_radix(&h[i..i + 2], 16);
        let nib = |i: usize| u8::from_str_radix(&h[i..i + 1], 16).map(|v| v * 17);
        let bad = |_| format!("invalid color '{s}' (expected #RRGGBB or #RRGGBBAA)");
        if !h.is_ascii() {
            return Err(format!("invalid color '{s}' (expected #RRGGBB or #RRGGBBAA)"));
        }
        match h.len() {
            3 => Ok(Self::rgb(
                nib(0).map_err(bad)?,
                nib(1).map_err(bad)?,
                nib(2).map_err(bad)?,
            )),
            6 => Ok(Self::rgb(
                byte(0).map_err(bad)?,
                byte(2).map_err(bad)?,
                byte(4).map_err(bad)?,
            )),
            8 => Ok(Self {
                r: byte(0).map_err(bad)?,
                g: byte(2).map_err(bad)?,
                b: byte(4).map_err(bad)?,
                a: byte(6).map_err(bad)?,
            }),
            _ => Err(format!("invalid color '{s}' (expected #RRGGBB or #RRGGBBAA)")),
        }
    }

    /// Componentes em `0.0..=1.0` (para o renderizador do Smithay).
    pub fn to_f32(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }
}

impl TryFrom<String> for Color {
    type Error = String;
    fn try_from(s: String) -> Result<Self, String> {
        Self::parse(&s)
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.a == 255 {
            write!(f, "#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
        } else {
            write!(f, "#{:02X}{:02X}{:02X}{:02X}", self.r, self.g, self.b, self.a)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_formats() {
        assert_eq!(Color::parse("#E81123").unwrap(), Color::rgb(0xE8, 0x11, 0x23));
        assert_eq!(Color::parse("000000").unwrap(), Color::rgb(0, 0, 0));
        assert_eq!(Color::parse("#fff").unwrap(), Color::rgb(255, 255, 255));
        assert_eq!(Color::parse("#11223344").unwrap().a, 0x44);
        assert!(Color::parse("#12").is_err());
        assert!(Color::parse("#zzzzzz").is_err());
        assert!(Color::parse("#ééé").is_err());
    }

    #[test]
    fn display_roundtrip() {
        let c = Color::hex(0x0078D7);
        assert_eq!(c.to_string(), "#0078D7");
        assert_eq!(Color::parse(&c.to_string()).unwrap(), c);
    }
}
