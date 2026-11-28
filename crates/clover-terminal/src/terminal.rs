//! O estado do terminal: as duas telas (a normal, com histórico, e a alternativa,
//! que o nvim e o less usam), o cursor, os modos e o que precisa ir de volta ao
//! programa (respostas a perguntas como "onde está o cursor?").
//!
//! O fluxo: os bytes do programa entram em [`Terminal::feed`], o [`Parser`] os
//! transforma em [`Action`]s e cada ação muda o estado aqui. As sequências `CSI`
//! (a maioria: mover o cursor, apagar, cores) ficam em `csi.rs`.

use crate::cell::{Cell, Style};
use crate::grid::Grid;
use crate::palette::{Colors, Rgb, indexed};
use crate::parser::{Action, Parser};
use crate::width::char_width;

/// Formato do cursor (o nvim troca: bloco no modo normal, barra no de inserção).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CursorShape {
    #[default]
    Block,
    Underline,
    Bar,
}

/// Quais eventos do mouse o programa quer receber.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MouseMode {
    /// Nenhum: o mouse é do terminal (seleção, rolagem).
    #[default]
    Off,
    /// Cliques (modo 1000).
    Click,
    /// Cliques e arrastos (1002).
    Drag,
    /// Cliques e qualquer movimento (1003).
    Motion,
}

/// Modos que o programa liga e desliga.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Modes {
    /// Setas mandam `ESC O A` em vez de `ESC [ A` (DECCKM, modo 1).
    pub app_cursor: bool,
    /// Teclado numérico manda sequências (DECKPAM, `ESC =`).
    pub app_keypad: bool,
    /// Escrever na última coluna pula para a linha de baixo (DECAWM, modo 7).
    pub autowrap: bool,
    /// Posições do cursor contam a partir da região de rolagem (DECOM, modo 6).
    pub origin: bool,
    /// Escrever empurra o texto para a direita (IRM, modo 4).
    pub insert: bool,
    /// LF também volta ao começo da linha, e Enter manda CR LF (LNM, modo 20).
    pub newline: bool,
    pub cursor_visible: bool,
    /// Texto colado vem entre `ESC[200~` e `ESC[201~` (modo 2004).
    pub bracketed_paste: bool,
    pub mouse: MouseMode,
    /// Eventos do mouse no formato SGR (`ESC[<0;10;5M`, modo 1006).
    pub mouse_sgr: bool,
    /// Avisar quando a janela ganha/perde o foco (modo 1004).
    pub focus_events: bool,
}

impl Default for Modes {
    fn default() -> Self {
        Modes {
            app_cursor: false,
            app_keypad: false,
            autowrap: true,
            origin: false,
            insert: false,
            newline: false,
            cursor_visible: true,
            bracketed_paste: false,
            mouse: MouseMode::Off,
            mouse_sgr: false,
            focus_events: false,
        }
    }
}

/// Conjuntos de caracteres: o normal e o de desenho de linhas do VT100 (que
/// programas antigos usam para molduras: `ESC ( 0` e depois `lqqk`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Charset {
    #[default]
    Ascii,
    LineDrawing,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cursor {
    pub row: usize,
    pub col: usize,
    /// O lápis: estilo dos próximos caracteres.
    pub style: Style,
    /// O último caractere foi escrito na última coluna: o próximo vai para a linha
    /// de baixo (só quando ele chegar, como nos terminais de verdade).
    pub pending_wrap: bool,
}

/// O que `ESC 7` guarda e `ESC 8` devolve.
#[derive(Clone, Copy, Debug, Default)]
struct SavedCursor {
    cursor: Cursor,
    origin: bool,
    charsets: [Charset; 2],
}

pub struct Terminal {
    parser: Parser,
    pub(crate) primary: Grid,
    pub(crate) alternate: Grid,
    /// A tela alternativa está à vista (nvim, less, htop).
    pub alt_screen: bool,
    pub cursor: Cursor,
    saved: Option<SavedCursor>,
    saved_alt: Option<SavedCursor>,
    /// Região de rolagem (linhas, incluindo as duas pontas).
    pub(crate) scroll_top: usize,
    pub(crate) scroll_bottom: usize,
    pub modes: Modes,
    pub cursor_shape: CursorShape,
    /// Paradas de tabulação (uma por coluna).
    pub(crate) tabs: Vec<bool>,
    pub(crate) charsets: [Charset; 2],
    /// Qual dos dois conjuntos está em uso (SI = 0, SO = 1).
    pub(crate) active_charset: usize,
    /// O último caractere escrito (para `CSI b`, repetir).
    pub(crate) last_char: Option<char>,
    pub colors: Colors,
    /// Título pedido pelo programa (OSC 0/2).
    pub title: String,
    /// Bytes a mandar de volta ao programa (respostas). Quem usa o terminal esvazia.
    pub replies: Vec<u8>,
    /// Texto que o programa pediu para copiar (OSC 52). Quem usa o terminal esvazia.
    pub copy_request: Option<String>,
    /// Tocou o sino (BEL).
    pub bell: bool,
}

impl Terminal {
    pub fn new(cols: usize, rows: usize, history: usize, colors: Colors) -> Terminal {
        let primary = Grid::new(cols, rows, history);
        let (cols, rows) = (primary.cols, primary.rows);
        Terminal {
            parser: Parser::new(),
            primary,
            alternate: Grid::new(cols, rows, 0),
            alt_screen: false,
            cursor: Cursor::default(),
            saved: None,
            saved_alt: None,
            scroll_top: 0,
            scroll_bottom: rows - 1,
            modes: Modes::default(),
            cursor_shape: CursorShape::Block,
            tabs: default_tabs(cols),
            charsets: [Charset::Ascii; 2],
            active_charset: 0,
            last_char: None,
            colors,
            title: String::new(),
            replies: Vec::new(),
            copy_request: None,
            bell: false,
        }
    }

    /// A tela à vista.
    pub fn grid(&self) -> &Grid {
        if self.alt_screen {
            &self.alternate
        } else {
            &self.primary
        }
    }

    pub(crate) fn grid_mut(&mut self) -> &mut Grid {
        if self.alt_screen {
            &mut self.alternate
        } else {
            &mut self.primary
        }
    }

    pub fn cols(&self) -> usize {
        self.primary.cols
    }

    pub fn rows(&self) -> usize {
        self.primary.rows
    }

    /// Processa a saída do programa.
    pub fn feed(&mut self, bytes: &[u8]) {
        for action in self.parser.feed(bytes) {
            match action {
                Action::Print(c) => self.print(c),
                Action::Control(byte) => self.control(byte),
                Action::Csi {
                    params,
                    private,
                    intermediates,
                    final_byte,
                } => self.csi(&params, private, &intermediates, final_byte),
                Action::Esc {
                    intermediates,
                    final_byte,
                } => self.esc(&intermediates, final_byte),
                Action::Osc(data) => self.osc(&data),
            }
        }
    }

    /// A cor RGB de uma cor de célula. `foreground` diz qual é a cor `Default`.
    pub fn rgb(&self, color: crate::cell::Color, foreground: bool) -> Rgb {
        match color {
            crate::cell::Color::Default if foreground => self.colors.foreground,
            crate::cell::Color::Default => self.colors.background,
            crate::cell::Color::Indexed(i) => indexed(i, &self.colors.base),
            crate::cell::Color::Rgb(r, g, b) => (r, g, b),
        }
    }

    // ---------------------------------------------------------------------
    // Texto
    // ---------------------------------------------------------------------

    fn print(&mut self, c: char) {
        let width = char_width(c);
        // Acentos que se combinam com a letra anterior: não guardamos (simplicidade).
        if width == 0 {
            return;
        }
        let c = self.translate_charset(c);
        let cols = self.cols();
        if self.cursor.pending_wrap && self.modes.autowrap {
            self.wrap_to_next_line();
        }
        // Caractere largo que não cabe no fim da linha: vai inteiro para a próxima.
        if width == 2 && self.cursor.col + 1 >= cols {
            if !self.modes.autowrap || cols < 2 {
                return;
            }
            self.wrap_to_next_line();
        }
        let (row, col) = (self.cursor.row, self.cursor.col);
        let style = self.cursor.style;
        if self.modes.insert {
            self.grid_mut().insert_cells(row, col, width, style);
        }
        self.clear_wide_neighbors(row, col, width);
        let grid = self.grid_mut();
        *grid.cell_mut(row, col) = Cell {
            c,
            style,
            width: width as u8,
        };
        if width == 2 {
            *grid.cell_mut(row, col + 1) = Cell {
                c: ' ',
                style,
                width: 0,
            };
        }
        self.last_char = Some(c);
        if col + width >= cols {
            self.cursor.col = cols - 1;
            self.cursor.pending_wrap = true;
        } else {
            self.cursor.col = col + width;
        }
    }

    /// Escrever por cima de metade de um caractere largo apaga a outra metade.
    fn clear_wide_neighbors(&mut self, row: usize, col: usize, width: usize) {
        let cols = self.cols();
        let grid = self.grid_mut();
        // A célula é a metade direita de um largo: a metade esquerda vira espaço.
        if grid.cell(row, col).width == 0 && col > 0 {
            grid.cell_mut(row, col - 1).c = ' ';
            grid.cell_mut(row, col - 1).width = 1;
        }
        // A última célula escrita é a metade esquerda de um largo: a direita vira espaço.
        let last = col + width - 1;
        if grid.cell(row, last).width == 2 && last + 1 < cols {
            grid.cell_mut(row, last + 1).c = ' ';
            grid.cell_mut(row, last + 1).width = 1;
        }
    }

    fn wrap_to_next_line(&mut self) {
        let row = self.cursor.row;
        self.grid_mut().lines[row].wrapped = true;
        self.cursor.col = 0;
        self.cursor.pending_wrap = false;
        self.line_feed();
    }

    fn translate_charset(&self, c: char) -> char {
        if self.charsets[self.active_charset] == Charset::LineDrawing {
            line_drawing(c)
        } else {
            c
        }
    }

    // ---------------------------------------------------------------------
    // Controles (BS, HT, LF, CR...)
    // ---------------------------------------------------------------------

    fn control(&mut self, byte: u8) {
        match byte {
            0x07 => self.bell = true,
            0x08 => {
                self.cursor.col = self.cursor.col.saturating_sub(1);
                self.cursor.pending_wrap = false;
            }
            0x09 => self.tab_forward(1),
            0x0A..=0x0C => {
                if self.modes.newline {
                    self.cursor.col = 0;
                }
                self.line_feed();
            }
            0x0D => {
                self.cursor.col = 0;
                self.cursor.pending_wrap = false;
            }
            0x0E => self.active_charset = 1,
            0x0F => self.active_charset = 0,
            _ => {}
        }
    }

    /// Desce uma linha; na última linha da região de rolagem, o texto sobe.
    pub(crate) fn line_feed(&mut self) {
        self.cursor.pending_wrap = false;
        if self.cursor.row == self.scroll_bottom {
            let (top, bottom, style) = (self.scroll_top, self.scroll_bottom, self.cursor.style);
            self.grid_mut().scroll_up(top, bottom, 1, style);
        } else if self.cursor.row + 1 < self.rows() {
            self.cursor.row += 1;
        }
    }

    /// Sobe uma linha; na primeira linha da região, o texto desce (RI, `ESC M`).
    pub(crate) fn reverse_line_feed(&mut self) {
        self.cursor.pending_wrap = false;
        if self.cursor.row == self.scroll_top {
            let (top, bottom, style) = (self.scroll_top, self.scroll_bottom, self.cursor.style);
            self.grid_mut().scroll_down(top, bottom, 1, style);
        } else if self.cursor.row > 0 {
            self.cursor.row -= 1;
        }
    }

    pub(crate) fn tab_forward(&mut self, count: usize) {
        let last = self.cols() - 1;
        for _ in 0..count {
            let mut col = self.cursor.col + 1;
            while col < last && !self.tabs[col] {
                col += 1;
            }
            self.cursor.col = col.min(last);
        }
        self.cursor.pending_wrap = false;
    }

    pub(crate) fn tab_backward(&mut self, count: usize) {
        for _ in 0..count {
            let mut col = self.cursor.col.saturating_sub(1);
            while col > 0 && !self.tabs[col] {
                col -= 1;
            }
            self.cursor.col = col;
        }
        self.cursor.pending_wrap = false;
    }

    // ---------------------------------------------------------------------
    // ESC
    // ---------------------------------------------------------------------

    fn esc(&mut self, intermediates: &[u8], final_byte: u8) {
        match (intermediates, final_byte) {
            ([], b'7') => self.save_cursor(),
            ([], b'8') => self.restore_cursor(),
            ([], b'D') => self.line_feed(),
            ([], b'E') => {
                self.cursor.col = 0;
                self.line_feed();
            }
            ([], b'H') => {
                let col = self.cursor.col;
                self.tabs[col] = true;
            }
            ([], b'M') => self.reverse_line_feed(),
            ([], b'c') => self.reset(),
            ([], b'=') => self.modes.app_keypad = true,
            ([], b'>') => self.modes.app_keypad = false,
            ([b'('], b'0') => self.charsets[0] = Charset::LineDrawing,
            ([b'('], _) => self.charsets[0] = Charset::Ascii,
            ([b')'], b'0') => self.charsets[1] = Charset::LineDrawing,
            ([b')'], _) => self.charsets[1] = Charset::Ascii,
            _ => {}
        }
    }

    pub(crate) fn save_cursor(&mut self) {
        let saved = SavedCursor {
            cursor: self.cursor,
            origin: self.modes.origin,
            charsets: self.charsets,
        };
        if self.alt_screen {
            self.saved_alt = Some(saved);
        } else {
            self.saved = Some(saved);
        }
    }

    pub(crate) fn restore_cursor(&mut self) {
        let saved = if self.alt_screen {
            self.saved_alt
        } else {
            self.saved
        };
        let saved = saved.unwrap_or_default();
        self.cursor = saved.cursor;
        self.cursor.row = self.cursor.row.min(self.rows() - 1);
        self.cursor.col = self.cursor.col.min(self.cols() - 1);
        self.modes.origin = saved.origin;
        self.charsets = saved.charsets;
    }

    /// Volta tudo ao começo (RIS, `ESC c`), mantendo o tamanho, as cores e o histórico.
    fn reset(&mut self) {
        let (cols, rows) = (self.cols(), self.rows());
        let history = std::mem::take(&mut self.primary.history);
        let max_history = self.primary.max_history;
        *self = Terminal::new(cols, rows, max_history, self.colors.clone());
        self.primary.history = history;
    }

    /// Volta os modos ao normal sem apagar a tela (DECSTR, `CSI ! p`).
    pub(crate) fn soft_reset(&mut self) {
        self.modes = Modes::default();
        self.cursor.style = Style::default();
        self.cursor.pending_wrap = false;
        self.scroll_top = 0;
        self.scroll_bottom = self.rows() - 1;
        self.charsets = [Charset::Ascii; 2];
        self.active_charset = 0;
        self.saved = None;
        self.saved_alt = None;
    }

    // ---------------------------------------------------------------------
    // OSC (título, área de transferência, perguntas de cor)
    // ---------------------------------------------------------------------

    fn osc(&mut self, data: &[u8]) {
        let text = String::from_utf8_lossy(data);
        let (code, rest) = text.split_once(';').unwrap_or((&text, ""));
        match code {
            "0" | "2" => self.title = rest.to_string(),
            "52" => {
                // `52;c;BASE64` copia; `52;c;?` pergunta (não respondemos: privacidade).
                let payload = rest.split_once(';').map(|(_, p)| p).unwrap_or("");
                if payload != "?"
                    && let Some(bytes) = decode_base64(payload)
                {
                    self.copy_request = Some(String::from_utf8_lossy(&bytes).into_owned());
                }
            }
            "10" if rest == "?" => self.reply_color(10, self.colors.foreground),
            "11" if rest == "?" => self.reply_color(11, self.colors.background),
            "12" if rest == "?" => self.reply_color(12, self.colors.cursor),
            "4" => {
                // `4;N;?`: qual é a cor N da paleta.
                if let Some((index, "?")) = rest.split_once(';')
                    && let Ok(index) = index.parse::<u8>()
                {
                    let rgb = indexed(index, &self.colors.base);
                    let reply = format!("\x1b]4;{index};{}\x1b\\", xterm_rgb(rgb));
                    self.replies.extend_from_slice(reply.as_bytes());
                }
            }
            _ => {}
        }
    }

    /// Responde uma pergunta de cor (o nvim pergunta o fundo para saber se é escuro).
    fn reply_color(&mut self, code: u8, rgb: Rgb) {
        let reply = format!("\x1b]{code};{}\x1b\\", xterm_rgb(rgb));
        self.replies.extend_from_slice(reply.as_bytes());
    }

    // ---------------------------------------------------------------------
    // Tela alternativa e tamanho
    // ---------------------------------------------------------------------

    /// Entra ou sai da tela alternativa. `save_cursor`: o modo 1049 também guarda e
    /// devolve o cursor.
    pub(crate) fn set_alt_screen(&mut self, on: bool, save_cursor: bool) {
        if on == self.alt_screen {
            return;
        }
        if on {
            if save_cursor {
                self.save_cursor();
            }
            self.alt_screen = true;
            let (rows, style) = (self.rows(), Style::default());
            self.alternate.erase_lines(0, rows, style);
        } else {
            self.alt_screen = false;
            if save_cursor {
                self.restore_cursor();
            }
        }
        self.cursor.pending_wrap = false;
    }

    /// Muda o tamanho da tela (a janela mudou de tamanho).
    pub fn resize(&mut self, cols: usize, rows: usize) {
        let cols = cols.max(1);
        let rows = rows.max(1);
        if cols == self.cols() && rows == self.rows() {
            return;
        }
        let moved = self.primary.resize(cols, rows, self.cursor.row);
        self.alternate.resize(cols, rows, self.cursor.row);
        if !self.alt_screen {
            self.cursor.row -= moved.min(self.cursor.row);
        }
        self.cursor.row = self.cursor.row.min(rows - 1);
        self.cursor.col = self.cursor.col.min(cols - 1);
        self.cursor.pending_wrap = false;
        self.scroll_top = 0;
        self.scroll_bottom = rows - 1;
        self.tabs = default_tabs(cols);
    }
}

/// Paradas de tabulação a cada 8 colunas.
fn default_tabs(cols: usize) -> Vec<bool> {
    (0..cols).map(|col| col > 0 && col % 8 == 0).collect()
}

/// Uma cor no formato das respostas do xterm: `rgb:RRRR/GGGG/BBBB`.
fn xterm_rgb((r, g, b): Rgb) -> String {
    format!("rgb:{r:02x}{r:02x}/{g:02x}{g:02x}/{b:02x}{b:02x}")
}

/// O conjunto de desenho de linhas do VT100: as letras `j`..`x` viram cantos e
/// linhas de moldura.
fn line_drawing(c: char) -> char {
    match c {
        '`' => '◆',
        'a' => '▒',
        'f' => '°',
        'g' => '±',
        'j' => '┘',
        'k' => '┐',
        'l' => '┌',
        'm' => '└',
        'n' => '┼',
        'o' => '⎺',
        'p' => '⎻',
        'q' => '─',
        'r' => '⎼',
        's' => '⎽',
        't' => '├',
        'u' => '┤',
        'v' => '┴',
        'w' => '┬',
        'x' => '│',
        'y' => '≤',
        'z' => '≥',
        '{' => 'π',
        '|' => '≠',
        '}' => '£',
        '~' => '·',
        _ => c,
    }
}

/// Decodifica base64 (o OSC 52 manda o texto copiado assim). `None` se inválido.
pub fn decode_base64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buffer: u32 = 0;
    let mut bits = 0;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b'\n' | b'\r' => continue,
            _ => return None,
        };
        buffer = (buffer << 6) | value as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buffer >> bits) as u8);
            buffer &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    pub(crate) fn term(cols: usize, rows: usize) -> Terminal {
        Terminal::new(cols, rows, 100, Colors::default())
    }

    /// O texto da tela, uma linha por linha.
    pub(crate) fn screen(t: &Terminal) -> Vec<String> {
        t.grid().lines.iter().map(|l| l.text()).collect()
    }

    #[test]
    fn texto_quebra_de_linha_e_rolagem() {
        let mut t = term(5, 3);
        t.feed(b"abc\r\ndef\r\nghi\r\njkl");
        assert_eq!(screen(&t), ["def", "ghi", "jkl"]);
        assert_eq!(t.primary.history.len(), 1);
        assert_eq!((t.cursor.row, t.cursor.col), (2, 3));
    }

    #[test]
    fn ultima_coluna_so_quebra_no_proximo_caractere() {
        let mut t = term(3, 2);
        t.feed(b"abc");
        assert_eq!((t.cursor.row, t.cursor.col), (0, 2));
        assert!(t.cursor.pending_wrap);
        t.feed(b"d");
        assert_eq!(screen(&t), ["abc", "d"]);
        assert!(t.grid().lines[0].wrapped);
        // CR no fim da linha não pula linha.
        let mut t = term(3, 2);
        t.feed(b"abc\rX");
        assert_eq!(screen(&t), ["Xbc", ""]);
    }

    #[test]
    fn caracteres_largos_ocupam_duas_colunas() {
        let mut t = term(4, 2);
        t.feed("中a".as_bytes());
        assert_eq!(t.cursor.col, 3);
        assert_eq!(t.grid().cell(0, 1).width, 0);
        // Não cabe no fim: vai para a próxima linha.
        t.feed("中".as_bytes());
        assert_eq!(screen(&t), ["中a", "中"]);
        // Escrever em cima da metade direita apaga o largo.
        t.feed(b"\x1b[1;2Hx");
        assert_eq!(screen(&t), [" xa", "中"]);
    }

    #[test]
    fn tabulacao_e_backspace() {
        let mut t = term(20, 1);
        t.feed(b"a\tb\x08c");
        assert_eq!(screen(&t), ["a       c"]);
    }

    #[test]
    fn desenho_de_linhas_do_vt100() {
        let mut t = term(5, 1);
        t.feed(b"\x1b(0lqk\x1b(Bq");
        assert_eq!(screen(&t), ["┌─┐q"]);
    }

    #[test]
    fn titulo_copia_e_perguntas_de_cor() {
        let mut t = term(5, 1);
        t.feed(b"\x1b]2;nvim\x07\x1b]52;c;Y2xvdmVy\x07\x1b]11;?\x07");
        assert_eq!(t.title, "nvim");
        assert_eq!(t.copy_request.as_deref(), Some("clover"));
        assert_eq!(
            String::from_utf8_lossy(&t.replies),
            "\x1b]11;rgb:0c0c/0c0c/0c0c\x1b\\"
        );
    }

    #[test]
    fn base64() {
        assert_eq!(decode_base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decode_base64("YQ").unwrap(), b"a");
        assert!(decode_base64("!!").is_none());
    }

    #[test]
    fn tela_alternativa_guarda_a_normal() {
        let mut t = term(5, 2);
        t.feed(b"shell\x1b[?1049h\x1b[Hvim");
        assert_eq!(screen(&t), ["vim", ""]);
        t.feed(b"\x1b[?1049l");
        assert_eq!(screen(&t), ["shell", ""]);
        assert_eq!((t.cursor.row, t.cursor.col), (0, 4));
    }

    #[test]
    fn mudar_tamanho_mantem_o_cursor_a_vista() {
        let mut t = term(5, 4);
        t.feed(b"a\r\nb\r\nc\r\nd");
        t.resize(3, 2);
        assert_eq!(screen(&t), ["c", "d"]);
        assert_eq!(t.cursor.row, 1);
        t.feed(b"!");
        assert_eq!(screen(&t), ["c", "d!"]);
    }

    #[test]
    fn reset_completo() {
        let mut t = term(5, 2);
        t.feed(b"\x1b[31mab\x1bc");
        assert_eq!(screen(&t), ["", ""]);
        assert_eq!(t.cursor, Cursor::default());
    }
}
