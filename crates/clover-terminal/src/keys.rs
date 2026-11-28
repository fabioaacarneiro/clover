//! O que o terminal manda ao programa quando o usuário digita, cola ou usa o mouse:
//! as sequências do xterm (setas, F1–F12, Home/End...), com os modificadores no
//! formato dele, e os eventos de mouse que o nvim pede.

use clover_ui::KeyPress;

use crate::terminal::Modes;

// Símbolos das teclas no xkb (`xkbcommon-keysyms.h`). Os `KP_` são do teclado numérico.
const BACKSPACE: u32 = 0xff08;
const TAB: u32 = 0xff09;
/// Shift+Tab chega assim em muitos layouts.
const ISO_LEFT_TAB: u32 = 0xfe20;
const RETURN: u32 = 0xff0d;
const KP_ENTER: u32 = 0xff8d;
const ESCAPE: u32 = 0xff1b;
const HOME: u32 = 0xff50;
const LEFT: u32 = 0xff51;
const UP: u32 = 0xff52;
const RIGHT: u32 = 0xff53;
const DOWN: u32 = 0xff54;
const PAGE_UP: u32 = 0xff55;
const PAGE_DOWN: u32 = 0xff56;
const END: u32 = 0xff57;
const INSERT: u32 = 0xff63;
const DELETE: u32 = 0xffff;
const KP_HOME: u32 = 0xff95;
const KP_LEFT: u32 = 0xff96;
const KP_UP: u32 = 0xff97;
const KP_RIGHT: u32 = 0xff98;
const KP_DOWN: u32 = 0xff99;
const KP_PAGE_UP: u32 = 0xff9a;
const KP_PAGE_DOWN: u32 = 0xff9b;
const KP_END: u32 = 0xff9c;
const KP_INSERT: u32 = 0xff9e;
const KP_DELETE: u32 = 0xff9f;
const F1: u32 = 0xffbe;
const F12: u32 = 0xffc9;

/// Os modificadores no formato do xterm: 1 + Shift + 2·Alt + 4·Ctrl (1 = nenhum).
fn modifier_code(press: &KeyPress) -> u8 {
    1 + press.shift as u8 + 2 * press.alt as u8 + 4 * press.ctrl as u8
}

/// Setas, Home e End: `ESC [ A` (ou `ESC O A` no modo de aplicação, que o nvim
/// liga), e `ESC [ 1 ; mods A` com modificadores.
fn cursor_key(final_byte: char, press: &KeyPress, modes: &Modes) -> Vec<u8> {
    let mods = modifier_code(press);
    if mods > 1 {
        format!("\x1b[1;{mods}{final_byte}").into_bytes()
    } else if modes.app_cursor {
        format!("\x1bO{final_byte}").into_bytes()
    } else {
        format!("\x1b[{final_byte}").into_bytes()
    }
}

/// Teclas do tipo `ESC [ número ~` (Insert, Delete, PgUp, PgDn, F5–F12).
fn tilde_key(code: u8, press: &KeyPress) -> Vec<u8> {
    let mods = modifier_code(press);
    if mods > 1 {
        format!("\x1b[{code};{mods}~").into_bytes()
    } else {
        format!("\x1b[{code}~").into_bytes()
    }
}

/// F1–F12.
fn function_key(number: u32, press: &KeyPress) -> Vec<u8> {
    let mods = modifier_code(press);
    // F1–F4 usam `ESC O P`..`S`; as outras, números com buracos (herança do VT220).
    let letter = ['P', 'Q', 'R', 'S'];
    if number <= 4 {
        let c = letter[(number - 1) as usize];
        if mods > 1 {
            return format!("\x1b[1;{mods}{c}").into_bytes();
        }
        return format!("\x1bO{c}").into_bytes();
    }
    let codes = [15, 17, 18, 19, 20, 21, 23, 24];
    tilde_key(codes[(number - 5) as usize], press)
}

/// Alt manda ESC antes do texto (é assim que o bash e o nvim reconhecem Alt+tecla).
fn with_alt(press: &KeyPress, bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() + 1);
    if press.alt {
        out.push(0x1b);
    }
    out.extend_from_slice(bytes);
    out
}

/// Ctrl+tecla vira um caractere de controle: Ctrl+C = 3, Ctrl+[ = ESC, Ctrl+Espaço = 0.
fn control_byte(keysym: u32) -> Option<u8> {
    let c = char::from_u32(keysym)?.to_ascii_uppercase();
    let byte = match c {
        ' ' | '2' | '@' => 0,
        'A'..='Z' | '[' | '\\' | ']' | '^' | '_' => c as u8 & 0x1f,
        '3' => 0x1b,
        '4' => 0x1c,
        '5' => 0x1d,
        '6' => 0x1e,
        '/' | '7' => 0x1f,
        '8' | '?' => 0x7f,
        _ => return None,
    };
    Some(byte)
}

/// Os bytes de uma tecla, ou `None` se ela não manda nada (Shift sozinho, por exemplo).
pub fn key_bytes(press: &KeyPress, modes: &Modes) -> Option<Vec<u8>> {
    let bytes = match press.keysym {
        BACKSPACE if press.ctrl => with_alt(press, b"\x08"),
        BACKSPACE => with_alt(press, b"\x7f"),
        TAB if press.shift => b"\x1b[Z".to_vec(),
        ISO_LEFT_TAB => b"\x1b[Z".to_vec(),
        TAB => with_alt(press, b"\t"),
        RETURN | KP_ENTER if modes.newline => with_alt(press, b"\r\n"),
        RETURN | KP_ENTER => with_alt(press, b"\r"),
        ESCAPE => with_alt(press, b"\x1b"),
        UP | KP_UP => cursor_key('A', press, modes),
        DOWN | KP_DOWN => cursor_key('B', press, modes),
        RIGHT | KP_RIGHT => cursor_key('C', press, modes),
        LEFT | KP_LEFT => cursor_key('D', press, modes),
        HOME | KP_HOME => cursor_key('H', press, modes),
        END | KP_END => cursor_key('F', press, modes),
        INSERT | KP_INSERT => tilde_key(2, press),
        DELETE | KP_DELETE => tilde_key(3, press),
        PAGE_UP | KP_PAGE_UP => tilde_key(5, press),
        PAGE_DOWN | KP_PAGE_DOWN => tilde_key(6, press),
        F1..=F12 => function_key(press.keysym - F1 + 1, press),
        keysym => {
            if press.ctrl
                && let Some(byte) = control_byte(keysym)
            {
                return Some(with_alt(press, &[byte]));
            }
            let text = press.text.as_ref()?;
            let printable = !text.is_empty() && !text.chars().any(char::is_control);
            if !printable {
                return None;
            }
            with_alt(press, text.as_bytes())
        }
    };
    Some(bytes)
}

/// Texto colado. Se o programa pediu (bracketed paste, o nvim pede), vai entre
/// marcadores, e o texto não pode fechar os marcadores antes da hora. As quebras
/// de linha viram Enter (CR).
pub fn paste_bytes(text: &str, bracketed: bool) -> Vec<u8> {
    let text = text.replace("\r\n", "\r").replace('\n', "\r");
    if bracketed {
        let safe = text.replace("\x1b[201~", "");
        format!("\x1b[200~{safe}\x1b[201~").into_bytes()
    } else {
        text.into_bytes()
    }
}

/// Um evento do mouse para mandar ao programa (quando ele pediu: modos 1000–1003).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseEvent {
    /// Botão apertado: 0 = esquerdo, 1 = do meio, 2 = direito.
    Press(u8),
    Release(u8),
    /// O mouse andou (com o botão segurado, se houver).
    Motion(Option<u8>),
    WheelUp,
    WheelDown,
}

/// Modificadores segurados durante um evento do mouse.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseMods {
    pub shift: bool,
    pub alt: bool,
    pub ctrl: bool,
}

/// Os bytes de um evento do mouse na célula `(col, row)` (contando de 0). `sgr`:
/// o formato novo (`ESC [ < b ; x ; y M`, modo 1006), sem limite de colunas; sem
/// ele, o formato antigo (`ESC [ M` e três bytes), que só vai até a coluna 223.
pub fn mouse_bytes(event: MouseEvent, col: usize, row: usize, mods: MouseMods, sgr: bool) -> Vec<u8> {
    let mut code: u32 = match event {
        MouseEvent::Press(button) => button as u32,
        // No formato antigo o "soltar" não diz qual botão (3 = "algum").
        MouseEvent::Release(button) if sgr => button as u32,
        MouseEvent::Release(_) => 3,
        MouseEvent::Motion(button) => 32 + button.map(|b| b as u32).unwrap_or(3),
        MouseEvent::WheelUp => 64,
        MouseEvent::WheelDown => 65,
    };
    code += 4 * mods.shift as u32 + 8 * mods.alt as u32 + 16 * mods.ctrl as u32;
    let released = matches!(event, MouseEvent::Release(_));
    if sgr {
        let end = if released { 'm' } else { 'M' };
        return format!("\x1b[<{code};{};{}{end}", col + 1, row + 1).into_bytes();
    }
    let byte = |value: usize| (32 + value).min(255) as u8;
    vec![
        0x1b,
        b'[',
        b'M',
        byte(code as usize),
        byte(col + 1),
        byte(row + 1),
    ]
}

/// Aviso de foco (modo 1004): `ESC [ I` ao ganhar, `ESC [ O` ao perder.
pub fn focus_bytes(focused: bool) -> &'static [u8] {
    if focused { b"\x1b[I" } else { b"\x1b[O" }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(keysym: u32, text: &str, ctrl: bool, shift: bool, alt: bool) -> KeyPress {
        KeyPress {
            keysym,
            text: (!text.is_empty()).then(|| text.to_string()),
            ctrl,
            shift,
            alt,
            logo: false,
        }
    }

    fn bytes(keysym: u32, text: &str, ctrl: bool, shift: bool, alt: bool, modes: &Modes) -> Option<Vec<u8>> {
        key_bytes(&press(keysym, text, ctrl, shift, alt), modes)
    }

    #[test]
    fn teclas_viram_sequencias_do_xterm() {
        let normal = Modes::default();
        let app = Modes {
            app_cursor: true,
            ..Modes::default()
        };
        assert_eq!(
            bytes('a' as u32, "a", false, false, false, &normal),
            Some(b"a".to_vec())
        );
        assert_eq!(
            bytes('c' as u32, "\x03", true, false, false, &normal),
            Some(vec![3])
        );
        assert_eq!(
            bytes('[' as u32, "", true, false, false, &normal),
            Some(vec![0x1b])
        );
        assert_eq!(
            bytes('b' as u32, "b", false, false, true, &normal),
            Some(b"\x1bb".to_vec())
        );
        assert_eq!(
            bytes(RETURN, "\r", false, false, false, &normal),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            bytes(BACKSPACE, "", false, false, false, &normal),
            Some(vec![0x7f])
        );
        assert_eq!(
            bytes(UP, "", false, false, false, &normal),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(bytes(UP, "", false, false, false, &app), Some(b"\x1bOA".to_vec()));
        assert_eq!(
            bytes(RIGHT, "", true, false, false, &normal),
            Some(b"\x1b[1;5C".to_vec())
        );
        assert_eq!(
            bytes(DELETE, "", false, false, false, &normal),
            Some(b"\x1b[3~".to_vec())
        );
        assert_eq!(
            bytes(F1, "", false, false, false, &normal),
            Some(b"\x1bOP".to_vec())
        );
        assert_eq!(
            bytes(F1 + 4, "", false, false, false, &normal),
            Some(b"\x1b[15~".to_vec())
        );
        assert_eq!(
            bytes(F12, "", false, true, false, &normal),
            Some(b"\x1b[24;2~".to_vec())
        );
        assert_eq!(
            bytes(TAB, "\t", false, true, false, &normal),
            Some(b"\x1b[Z".to_vec())
        );
        // Shift sozinho não manda nada.
        assert_eq!(bytes(0xffe1, "", false, true, false, &normal), None);
        // Texto acentuado vem pronto do layout do teclado.
        assert_eq!(
            bytes(0xe7, "ç", false, false, false, &normal),
            Some("ç".as_bytes().to_vec())
        );
    }

    #[test]
    fn colar_com_e_sem_marcadores() {
        assert_eq!(paste_bytes("a\nb", false), b"a\rb".to_vec());
        assert_eq!(paste_bytes("x\x1b[201~y", true), b"\x1b[200~xy\x1b[201~".to_vec());
    }

    #[test]
    fn eventos_do_mouse() {
        let none = MouseMods::default();
        assert_eq!(
            mouse_bytes(MouseEvent::Press(0), 9, 4, none, true),
            b"\x1b[<0;10;5M"
        );
        assert_eq!(
            mouse_bytes(MouseEvent::Release(0), 9, 4, none, true),
            b"\x1b[<0;10;5m"
        );
        assert_eq!(
            mouse_bytes(MouseEvent::WheelDown, 0, 0, none, true),
            b"\x1b[<65;1;1M"
        );
        assert_eq!(
            mouse_bytes(MouseEvent::Motion(Some(0)), 0, 0, none, true),
            b"\x1b[<32;1;1M"
        );
        let ctrl = MouseMods { ctrl: true, ..none };
        assert_eq!(
            mouse_bytes(MouseEvent::Press(2), 0, 0, ctrl, true),
            b"\x1b[<18;1;1M"
        );
        assert_eq!(mouse_bytes(MouseEvent::Press(0), 0, 0, none, false), b"\x1b[M !!");
        assert_eq!(
            mouse_bytes(MouseEvent::Release(0), 0, 0, none, false),
            b"\x1b[M#!!"
        );
    }
}
