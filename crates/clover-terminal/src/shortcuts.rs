//! Os atalhos do terminal (copiar, colar, fonte maior...), lidos do `terminal.lua`
//! no formato `ctrl+shift+c`.

use clover_config::terminal::TerminalKeys;
use clover_ui::KeyPress;

/// O que um atalho faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Copy,
    Paste,
    FontBigger,
    FontSmaller,
    FontReset,
    ScrollUp,
    ScrollDown,
    NewWindow,
}

/// Um atalho já interpretado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    /// O símbolo da tecla no xkb (letras em minúscula).
    pub keysym: u32,
}

/// Nomes de teclas aceitos além de uma letra ou número.
fn named_key(name: &str) -> Option<u32> {
    let keysym = match name {
        "plus" => '+' as u32,
        "minus" => '-' as u32,
        "equal" => '=' as u32,
        "space" => ' ' as u32,
        "insert" => 0xff63,
        "delete" => 0xffff,
        "home" => 0xff50,
        "end" => 0xff57,
        "page_up" => 0xff55,
        "page_down" => 0xff56,
        "up" => 0xff52,
        "down" => 0xff54,
        _ => {
            // F1..F12
            let number: u32 = name.strip_prefix('f')?.parse().ok()?;
            if !(1..=12).contains(&number) {
                return None;
            }
            0xffbe + number - 1
        }
    };
    Some(keysym)
}

/// Lê `ctrl+shift+c`. `None` se o texto não for um atalho válido.
pub fn parse(text: &str) -> Option<Shortcut> {
    let mut shortcut = Shortcut {
        ctrl: false,
        shift: false,
        alt: false,
        keysym: 0,
    };
    for part in text.to_lowercase().split('+') {
        let part = part.trim();
        match part {
            "ctrl" | "control" => shortcut.ctrl = true,
            "shift" => shortcut.shift = true,
            "alt" => shortcut.alt = true,
            _ => {
                let mut chars = part.chars();
                shortcut.keysym = match (chars.next(), chars.next()) {
                    (Some(c), None) => c as u32,
                    _ => named_key(part)?,
                };
            }
        }
    }
    (shortcut.keysym != 0).then_some(shortcut)
}

/// Letras maiúsculas (com Shift) contam como a minúscula.
fn lowercase(keysym: u32) -> u32 {
    match char::from_u32(keysym) {
        Some(c) if c.is_ascii_uppercase() => c.to_ascii_lowercase() as u32,
        _ => keysym,
    }
}

impl Shortcut {
    pub fn matches(&self, press: &KeyPress) -> bool {
        let same_mods = press.ctrl == self.ctrl && press.alt == self.alt;
        // "plus": em muitos teclados o + precisa de Shift (Shift+=), então aceita o
        // `=`, o `+` e o + do teclado numérico, com ou sem Shift.
        if self.keysym == '+' as u32 {
            const KP_ADD: u32 = 0xffab;
            let plus_key = matches!(press.keysym, 0x2b | 0x3d | KP_ADD);
            return same_mods && plus_key;
        }
        if self.keysym == '-' as u32 {
            const KP_SUBTRACT: u32 = 0xffad;
            let minus_key = matches!(press.keysym, 0x2d | KP_SUBTRACT);
            return same_mods && minus_key && press.shift == self.shift;
        }
        same_mods && press.shift == self.shift && lowercase(press.keysym) == self.keysym
    }
}

/// Todos os atalhos do `terminal.lua`. Os inválidos ficam de fora e voltam como
/// mensagens.
pub fn from_config(keys: &TerminalKeys) -> (Vec<(Shortcut, Command)>, Vec<String>) {
    let pairs = [
        (&keys.copy, Command::Copy),
        (&keys.paste, Command::Paste),
        (&keys.font_bigger, Command::FontBigger),
        (&keys.font_smaller, Command::FontSmaller),
        (&keys.font_reset, Command::FontReset),
        (&keys.scroll_up, Command::ScrollUp),
        (&keys.scroll_down, Command::ScrollDown),
        (&keys.new_window, Command::NewWindow),
    ];
    let mut shortcuts = Vec::new();
    let mut errors = Vec::new();
    for (text, command) in pairs {
        if text.is_empty() {
            continue;
        }
        match parse(text) {
            Some(shortcut) => shortcuts.push((shortcut, command)),
            None => errors.push(format!("terminal.lua: invalid shortcut '{text}'")),
        }
    }
    (shortcuts, errors)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(keysym: u32, ctrl: bool, shift: bool) -> KeyPress {
        KeyPress {
            keysym,
            ctrl,
            shift,
            ..KeyPress::default()
        }
    }

    #[test]
    fn le_atalhos() {
        let s = parse("ctrl+shift+c").unwrap();
        assert!(s.ctrl && s.shift && !s.alt);
        assert_eq!(s.keysym, 'c' as u32);
        assert_eq!(parse("shift+page_up").unwrap().keysym, 0xff55);
        assert_eq!(parse("ctrl+f5").unwrap().keysym, 0xffc2);
        assert!(parse("ctrl+").is_none());
        assert!(parse("ctrl+banana").is_none());
    }

    #[test]
    fn combina_com_a_tecla() {
        let copy = parse("ctrl+shift+c").unwrap();
        // Com Shift a letra chega maiúscula.
        assert!(copy.matches(&press('C' as u32, true, true)));
        assert!(!copy.matches(&press('c' as u32, true, false)));
        let bigger = parse("ctrl+plus").unwrap();
        assert!(bigger.matches(&press('=' as u32, true, false)));
        assert!(bigger.matches(&press('+' as u32, true, true)));
        assert!(!bigger.matches(&press('+' as u32, false, true)));
    }

    #[test]
    fn atalhos_do_config() {
        let keys = TerminalKeys {
            copy: "ctrl+nada".into(),
            paste: String::new(),
            ..TerminalKeys::default()
        };
        let (shortcuts, errors) = from_config(&keys);
        assert_eq!(errors.len(), 1);
        assert_eq!(shortcuts.len(), 6);
    }
}
