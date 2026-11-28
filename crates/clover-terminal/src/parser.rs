//! Decodificador dos bytes que um programa escreve no terminal: texto em UTF-8,
//! caracteres de controle e sequências de escape (ESC, CSI, OSC).
//!
//! Segue a máquina de estados dos terminais DEC VT500 (a mesma dos terminais
//! modernos), sem interpretar nada: cada parte completa vira uma [`Action`], e quem
//! decide o que ela faz é o [`crate::terminal::Terminal`].
//!
//! Exemplo: `"a\x1b[1;31mb"` vira `Print('a')`, `Csi { params: [[1], [31]], final_byte: b'm', .. }`,
//! `Print('b')`.
//!
//! DCS, SOS, PM e APC (imagens, tmux) são lidas e ignoradas até o terminador.

/// Limites para sequências malformadas ou maliciosas não crescerem sem fim.
const MAX_PARAMS: usize = 32;
const MAX_SUBPARAMS: usize = 8;
const MAX_INTERMEDIATES: usize = 2;
/// O maior OSC aceito (OSC 52 traz o texto copiado em base64).
const MAX_OSC: usize = 1 << 20;

/// Uma parte decodificada.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Um caractere de texto.
    Print(char),
    /// Um caractere de controle (BEL, BS, HT, LF, CR...).
    Control(u8),
    /// `ESC [ ...`: parâmetros (cada um com os subparâmetros separados por `:`), o
    /// marcador privado (`?`, `>`, `<`, `=`), os intermediários e o byte final.
    Csi {
        params: Vec<Vec<u16>>,
        private: Option<u8>,
        intermediates: Vec<u8>,
        final_byte: u8,
    },
    /// `ESC` seguido de intermediários e do byte final (ex.: `ESC 7`, `ESC ( 0`).
    Esc { intermediates: Vec<u8>, final_byte: u8 },
    /// `ESC ] ...`: o texto entre o começo e o terminador (BEL ou `ESC \`).
    Osc(Vec<u8>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum State {
    #[default]
    Ground,
    Escape,
    EscapeIntermediate,
    CsiEntry,
    CsiParam,
    CsiIntermediate,
    /// CSI malformada: ignora até o byte final.
    CsiIgnore,
    OscString,
    /// DCS, SOS, PM, APC: o conteúdo é ignorado até o terminador.
    IgnoredString,
}

/// O decodificador. Guarda o estado entre um pedaço de bytes e outro (uma sequência
/// pode chegar partida em duas leituras do PTY).
#[derive(Debug, Default)]
pub struct Parser {
    state: State,
    params: Vec<Vec<u16>>,
    /// Há um parâmetro em construção (vieram dígitos ou `:` desde o último `;`).
    param_started: bool,
    private: Option<u8>,
    intermediates: Vec<u8>,
    osc: Vec<u8>,
    /// UTF-8: bytes já lidos do caractere atual e quantos ainda faltam.
    utf8: Vec<u8>,
    utf8_missing: usize,
}

impl Parser {
    pub fn new() -> Self {
        Self::default()
    }

    /// Decodifica um pedaço de bytes e devolve as partes completas.
    pub fn feed(&mut self, bytes: &[u8]) -> Vec<Action> {
        let mut actions = Vec::new();
        for &byte in bytes {
            self.byte(byte, &mut actions);
        }
        actions
    }

    fn byte(&mut self, byte: u8, out: &mut Vec<Action>) {
        if self.utf8_missing > 0 && self.continue_utf8(byte, out) {
            return;
        }

        // Valem em qualquer estado: cancelar (CAN, SUB) e começar outra sequência (ESC).
        match byte {
            0x18 | 0x1A => {
                self.state = State::Ground;
                out.push(Action::Control(byte));
                return;
            }
            0x1B => {
                if self.state == State::OscString {
                    out.push(Action::Osc(std::mem::take(&mut self.osc)));
                }
                self.intermediates.clear();
                self.state = State::Escape;
                return;
            }
            _ => {}
        }

        match self.state {
            State::Ground => self.ground(byte, out),
            State::Escape => self.escape(byte, out),
            State::EscapeIntermediate => self.escape_intermediate(byte, out),
            State::CsiEntry | State::CsiParam => self.csi_param(byte, out),
            State::CsiIntermediate => self.csi_intermediate(byte, out),
            State::CsiIgnore => match byte {
                0x00..=0x1F => out.push(Action::Control(byte)),
                0x40..=0x7E => self.state = State::Ground,
                _ => {}
            },
            State::OscString => self.osc_string(byte, out),
            State::IgnoredString => {}
        }
    }

    fn ground(&mut self, byte: u8, out: &mut Vec<Action>) {
        match byte {
            0x00..=0x1F => out.push(Action::Control(byte)),
            0x20..=0x7E => out.push(Action::Print(byte as char)),
            0x7F => {}
            _ => self.start_utf8(byte, out),
        }
    }

    fn escape(&mut self, byte: u8, out: &mut Vec<Action>) {
        match byte {
            0x00..=0x1F => out.push(Action::Control(byte)),
            0x20..=0x2F => {
                self.collect(byte);
                self.state = State::EscapeIntermediate;
            }
            b'[' => self.start_csi(),
            b']' => {
                self.osc.clear();
                self.state = State::OscString;
            }
            b'P' | b'X' | b'^' | b'_' => self.state = State::IgnoredString,
            0x30..=0x7E => self.dispatch_esc(byte, out),
            _ => {}
        }
    }

    fn escape_intermediate(&mut self, byte: u8, out: &mut Vec<Action>) {
        match byte {
            0x00..=0x1F => out.push(Action::Control(byte)),
            0x20..=0x2F => self.collect(byte),
            0x30..=0x7E => self.dispatch_esc(byte, out),
            _ => {}
        }
    }

    fn csi_param(&mut self, byte: u8, out: &mut Vec<Action>) {
        let at_entry = self.state == State::CsiEntry;
        match byte {
            0x00..=0x1F => out.push(Action::Control(byte)),
            b'0'..=b'9' => {
                self.digit(byte);
                self.state = State::CsiParam;
            }
            b';' => {
                self.next_param();
                self.state = State::CsiParam;
            }
            b':' => {
                self.next_subparam();
                self.state = State::CsiParam;
            }
            // O marcador privado só vale logo depois do `[`.
            0x3C..=0x3F if at_entry => {
                self.private = Some(byte);
                self.state = State::CsiParam;
            }
            0x3C..=0x3F => self.state = State::CsiIgnore,
            0x20..=0x2F => {
                self.collect(byte);
                self.state = State::CsiIntermediate;
            }
            0x40..=0x7E => self.dispatch_csi(byte, out),
            _ => {}
        }
    }

    fn csi_intermediate(&mut self, byte: u8, out: &mut Vec<Action>) {
        match byte {
            0x00..=0x1F => out.push(Action::Control(byte)),
            0x20..=0x2F => self.collect(byte),
            0x30..=0x3F => self.state = State::CsiIgnore,
            0x40..=0x7E => self.dispatch_csi(byte, out),
            _ => {}
        }
    }

    fn osc_string(&mut self, byte: u8, out: &mut Vec<Action>) {
        match byte {
            // BEL também termina (o xterm aceita, e quase todo programa usa).
            0x07 => {
                out.push(Action::Osc(std::mem::take(&mut self.osc)));
                self.state = State::Ground;
            }
            0x00..=0x1F => {}
            _ => {
                if self.osc.len() < MAX_OSC {
                    self.osc.push(byte);
                }
            }
        }
    }

    // ---------------------------------------------------------------------
    // UTF-8
    // ---------------------------------------------------------------------

    fn start_utf8(&mut self, byte: u8, out: &mut Vec<Action>) {
        let missing = match byte {
            0xC2..=0xDF => 1,
            0xE0..=0xEF => 2,
            0xF0..=0xF4 => 3,
            _ => {
                out.push(Action::Print(char::REPLACEMENT_CHARACTER));
                return;
            }
        };
        self.utf8.clear();
        self.utf8.push(byte);
        self.utf8_missing = missing;
    }

    /// Um byte no meio de um caractere UTF-8. Devolve `true` se o byte foi usado; se
    /// a sequência foi interrompida, o caractere incompleto vira � e o byte segue.
    fn continue_utf8(&mut self, byte: u8, out: &mut Vec<Action>) -> bool {
        let is_continuation = byte & 0xC0 == 0x80;
        if !is_continuation {
            self.utf8_missing = 0;
            out.push(Action::Print(char::REPLACEMENT_CHARACTER));
            return false;
        }
        self.utf8.push(byte);
        self.utf8_missing -= 1;
        if self.utf8_missing == 0 {
            let decoded = std::str::from_utf8(&self.utf8)
                .ok()
                .and_then(|s| s.chars().next());
            out.push(Action::Print(decoded.unwrap_or(char::REPLACEMENT_CHARACTER)));
        }
        true
    }

    // ---------------------------------------------------------------------
    // Parâmetros
    // ---------------------------------------------------------------------

    fn start_csi(&mut self) {
        self.params.clear();
        self.param_started = false;
        self.private = None;
        self.intermediates.clear();
        self.state = State::CsiEntry;
    }

    fn collect(&mut self, byte: u8) {
        if self.intermediates.len() < MAX_INTERMEDIATES {
            self.intermediates.push(byte);
        }
    }

    /// Garante que há um parâmetro em construção. Devolve `false` se já há demais.
    fn ensure_param(&mut self) -> bool {
        if !self.param_started {
            if self.params.len() >= MAX_PARAMS {
                return false;
            }
            self.params.push(vec![0]);
            self.param_started = true;
        }
        true
    }

    fn digit(&mut self, byte: u8) {
        if !self.ensure_param() {
            return;
        }
        if let Some(param) = self.params.last_mut()
            && let Some(value) = param.last_mut()
        {
            *value = value.saturating_mul(10).saturating_add((byte - b'0') as u16);
        }
    }

    /// `;`: fecha o parâmetro atual (vazio vale 0) e começa outro.
    fn next_param(&mut self) {
        if !self.param_started && self.params.len() < MAX_PARAMS {
            self.params.push(vec![0]);
        }
        self.param_started = false;
    }

    /// `:`: outro subparâmetro do mesmo parâmetro (`38:2::255:0:0`).
    fn next_subparam(&mut self) {
        if !self.ensure_param() {
            return;
        }
        if let Some(param) = self.params.last_mut()
            && param.len() < MAX_SUBPARAMS
        {
            param.push(0);
        }
    }

    fn dispatch_csi(&mut self, final_byte: u8, out: &mut Vec<Action>) {
        out.push(Action::Csi {
            params: std::mem::take(&mut self.params),
            private: self.private,
            intermediates: self.intermediates.clone(),
            final_byte,
        });
        self.state = State::Ground;
    }

    fn dispatch_esc(&mut self, final_byte: u8, out: &mut Vec<Action>) {
        out.push(Action::Esc {
            intermediates: self.intermediates.clone(),
            final_byte,
        });
        self.state = State::Ground;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Escreve as ações de um jeito curto para comparar nos testes.
    fn parse(bytes: &[u8]) -> Vec<String> {
        let mut parser = Parser::new();
        let mut out = Vec::new();
        for action in parser.feed(bytes) {
            out.push(match action {
                Action::Print(c) => format!("p{c}"),
                Action::Control(b) => format!("x{b}"),
                Action::Csi {
                    params,
                    private,
                    intermediates,
                    final_byte,
                } => {
                    let private = private.map(|p| (p as char).to_string()).unwrap_or_default();
                    let inter = String::from_utf8_lossy(&intermediates);
                    format!("csi{private}{params:?}{inter}{}", final_byte as char)
                }
                Action::Esc {
                    intermediates,
                    final_byte,
                } => format!(
                    "esc{}{}",
                    String::from_utf8_lossy(&intermediates),
                    final_byte as char
                ),
                Action::Osc(data) => format!("osc{}", String::from_utf8_lossy(&data)),
            });
        }
        out
    }

    #[test]
    fn texto_utf8_e_controles() {
        assert_eq!(parse("aç\r\n".as_bytes()), ["pa", "pç", "x13", "x10"]);
        assert_eq!(parse("€😀".as_bytes()), ["p€", "p😀"]);
        // Byte inválido e sequência interrompida viram �.
        assert_eq!(parse(b"\xffa"), ["p\u{fffd}", "pa"]);
        assert_eq!(parse(b"\xe2\x82a"), ["p\u{fffd}", "pa"]);
    }

    #[test]
    fn utf8_partido_em_duas_leituras() {
        let mut parser = Parser::new();
        let bytes = "é".as_bytes();
        assert!(parser.feed(&bytes[..1]).is_empty());
        assert_eq!(parser.feed(&bytes[1..]), [Action::Print('é')]);
    }

    #[test]
    fn csi_com_parametros_vazios_privados_e_subparametros() {
        assert_eq!(parse(b"\x1b[H"), ["csi[]H"]);
        assert_eq!(parse(b"\x1b[1;2H"), ["csi[[1], [2]]H"]);
        assert_eq!(parse(b"\x1b[;5H"), ["csi[[0], [5]]H"]);
        assert_eq!(parse(b"\x1b[?1049h"), ["csi?[[1049]]h"]);
        assert_eq!(parse(b"\x1b[38:2::255:0:0m"), ["csi[[38, 2, 0, 255, 0, 0]]m"]);
        assert_eq!(parse(b"\x1b[2 q"), ["csi[[2]] q"]);
    }

    #[test]
    fn controle_no_meio_de_csi_e_cancelamento() {
        assert_eq!(parse(b"\x1b[1\n;2H"), ["x10", "csi[[1], [2]]H"]);
        assert_eq!(parse(b"\x1b[12\x18a"), ["x24", "pa"]);
        // Marcador privado fora do lugar: a sequência é ignorada.
        assert_eq!(parse(b"\x1b[1?2hx"), ["px"]);
    }

    #[test]
    fn osc_com_bel_e_com_st() {
        assert_eq!(parse(b"\x1b]0;t\xc3\xadtulo\x07a"), ["osc0;título", "pa"]);
        assert_eq!(parse(b"\x1b]2;x\x1b\\b"), ["osc2;x", "esc\\", "pb"]);
    }

    #[test]
    fn esc_e_strings_ignoradas() {
        assert_eq!(parse(b"\x1b7\x1b(0\x1b#8"), ["esc7", "esc(0", "esc#8"]);
        assert_eq!(parse(b"\x1bPq#0;2\x1b\\a"), ["esc\\", "pa"]);
        assert_eq!(parse(b"\x1b_Gx\x1b\\a"), ["esc\\", "pa"]);
    }
}
