//! As sequências `CSI` (`ESC [ ... letra`): mover o cursor, apagar, inserir e
//! apagar linhas, rolar, cores (SGR), modos e perguntas do programa.
//!
//! Referência: a lista de sequências do xterm ("ctlseqs"). Os nomes em maiúsculas
//! nos comentários (CUP, ED, DECSET...) são os nomes oficiais, para quem quiser
//! procurar.

use crate::sgr;
use crate::terminal::{CursorShape, MouseMode, Terminal};

/// O parâmetro `index`, ou `default` se ele faltou ou é 0 (quase toda sequência
/// trata 0 como "o padrão", que costuma ser 1).
fn param(params: &[Vec<u16>], index: usize, default: usize) -> usize {
    match params.get(index).map(|p| p[0]) {
        Some(0) | None => default,
        Some(value) => value as usize,
    }
}

/// O parâmetro `index` como veio (0 se faltou).
fn raw(params: &[Vec<u16>], index: usize) -> u16 {
    params.get(index).map(|p| p[0]).unwrap_or(0)
}

impl Terminal {
    pub(crate) fn csi(
        &mut self,
        params: &[Vec<u16>],
        private: Option<u8>,
        intermediates: &[u8],
        final_byte: u8,
    ) {
        match (private, intermediates, final_byte) {
            (None, [], _) => self.csi_plain(params, final_byte),
            (Some(b'?'), [], b'h') => self.set_private_modes(params, true),
            (Some(b'?'), [], b'l') => self.set_private_modes(params, false),
            // DECRQM: o programa pergunta se um modo está ligado.
            (Some(b'?'), [b'$'], b'p') => self.report_private_mode(raw(params, 0)),
            // DA2: qual terminal é este.
            (Some(b'>'), [], b'c') => self.replies.extend_from_slice(b"\x1b[>1;10;0c"),
            // DECSCUSR: formato do cursor (1–2 bloco, 3–4 sublinhado, 5–6 barra).
            (None, [b' '], b'q') => {
                self.cursor_shape = match raw(params, 0) {
                    3 | 4 => CursorShape::Underline,
                    5 | 6 => CursorShape::Bar,
                    _ => CursorShape::Block,
                };
            }
            // DECSTR: volta os modos ao normal.
            (None, [b'!'], b'p') => self.soft_reset(),
            // O resto (teclado do kitty, modificadores do xterm...) é ignorado: o
            // programa percebe que não temos e usa o jeito comum.
            _ => {}
        }
    }

    /// As sequências sem marcador privado.
    fn csi_plain(&mut self, params: &[Vec<u16>], final_byte: u8) {
        let n = param(params, 0, 1);
        match final_byte {
            b'@' => self.insert_blank(n),
            b'A' => self.move_up(n),
            b'B' | b'e' => self.move_down(n),
            b'C' | b'a' => self.move_to_col(self.cursor.col + n),
            b'D' => self.move_to_col(self.cursor.col.saturating_sub(n)),
            b'E' => {
                self.move_down(n);
                self.cursor.col = 0;
            }
            b'F' => {
                self.move_up(n);
                self.cursor.col = 0;
            }
            b'G' | b'`' => self.move_to_col(n - 1),
            b'H' | b'f' => self.move_to(param(params, 0, 1) - 1, param(params, 1, 1) - 1),
            b'I' => self.tab_forward(n),
            b'J' => self.erase_display(raw(params, 0)),
            b'K' => self.erase_line(raw(params, 0)),
            b'L' => self.insert_lines(n),
            b'M' => self.delete_lines(n),
            b'P' => {
                let (row, col, style) = (self.cursor.row, self.cursor.col, self.cursor.style);
                self.grid_mut().delete_cells(row, col, n, style);
            }
            b'S' => {
                let (top, bottom, style) = (self.scroll_top, self.scroll_bottom, self.cursor.style);
                self.grid_mut().scroll_up(top, bottom, n, style);
            }
            b'T' => {
                let (top, bottom, style) = (self.scroll_top, self.scroll_bottom, self.cursor.style);
                self.grid_mut().scroll_down(top, bottom, n, style);
            }
            b'X' => {
                let (row, col, style) = (self.cursor.row, self.cursor.col, self.cursor.style);
                self.grid_mut().erase(row, col, col + n, style);
            }
            b'Z' => self.tab_backward(n),
            b'b' => {
                // REP: repete o último caractere.
                if let Some(c) = self.last_char {
                    let text: String = std::iter::repeat_n(c, n.min(65535)).collect();
                    self.feed(text.as_bytes());
                }
            }
            // DA1: "sou um VT220 com cores".
            b'c' => self.replies.extend_from_slice(b"\x1b[?62;22c"),
            b'd' => {
                let row = self.origin_row(n - 1);
                self.move_to_row(row);
            }
            b'g' => self.clear_tabs(raw(params, 0)),
            b'h' => self.set_ansi_modes(params, true),
            b'l' => self.set_ansi_modes(params, false),
            b'm' => sgr::apply(params, &mut self.cursor.style),
            b'n' => self.device_status(raw(params, 0)),
            b'r' => {
                let top = param(params, 0, 1) - 1;
                let bottom = param(params, 1, self.rows()) - 1;
                self.set_scroll_region(top, bottom);
            }
            b's' if params.is_empty() => self.save_cursor(),
            b'u' if params.is_empty() => self.restore_cursor(),
            // Pergunta o tamanho em caracteres (`CSI 18 t`).
            b't' if raw(params, 0) == 18 => {
                let reply = format!("\x1b[8;{};{}t", self.rows(), self.cols());
                self.replies.extend_from_slice(reply.as_bytes());
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------------------
    // Cursor
    // ---------------------------------------------------------------------

    /// Linha da tela para uma linha pedida pelo programa: no modo de origem (DECOM),
    /// as linhas contam a partir do topo da região de rolagem.
    fn origin_row(&self, row: usize) -> usize {
        if self.modes.origin {
            (self.scroll_top + row).min(self.scroll_bottom)
        } else {
            row
        }
    }

    fn move_to_row(&mut self, row: usize) {
        self.cursor.row = row.min(self.rows() - 1);
        self.cursor.pending_wrap = false;
    }

    fn move_to_col(&mut self, col: usize) {
        self.cursor.col = col.min(self.cols() - 1);
        self.cursor.pending_wrap = false;
    }

    /// CUP: vai para a linha e coluna (contando de 0).
    fn move_to(&mut self, row: usize, col: usize) {
        let row = self.origin_row(row);
        self.move_to_row(row);
        self.move_to_col(col);
    }

    /// Sobe `n` linhas sem sair da região de rolagem (se o cursor está nela).
    fn move_up(&mut self, n: usize) {
        let limit = if self.cursor.row >= self.scroll_top {
            self.scroll_top
        } else {
            0
        };
        let row = self.cursor.row.saturating_sub(n).max(limit);
        self.move_to_row(row);
    }

    fn move_down(&mut self, n: usize) {
        let limit = if self.cursor.row <= self.scroll_bottom {
            self.scroll_bottom
        } else {
            self.rows() - 1
        };
        let row = (self.cursor.row + n).min(limit);
        self.move_to_row(row);
    }

    // ---------------------------------------------------------------------
    // Apagar, inserir, rolar
    // ---------------------------------------------------------------------

    /// ED: 0 = do cursor até o fim, 1 = do começo até o cursor, 2 = tudo,
    /// 3 = o histórico.
    fn erase_display(&mut self, mode: u16) {
        let (row, col, style) = (self.cursor.row, self.cursor.col, self.cursor.style);
        let (cols, rows) = (self.cols(), self.rows());
        let grid = self.grid_mut();
        match mode {
            0 => {
                grid.erase(row, col, cols, style);
                grid.erase_lines(row + 1, rows, style);
            }
            1 => {
                grid.erase_lines(0, row, style);
                grid.erase(row, 0, col + 1, style);
            }
            2 => grid.erase_lines(0, rows, style),
            3 => grid.history.clear(),
            _ => {}
        }
        self.cursor.pending_wrap = false;
    }

    /// EL: 0 = do cursor até o fim da linha, 1 = do começo até o cursor, 2 = a linha.
    fn erase_line(&mut self, mode: u16) {
        let (row, col, style) = (self.cursor.row, self.cursor.col, self.cursor.style);
        let cols = self.cols();
        let grid = self.grid_mut();
        match mode {
            0 => grid.erase(row, col, cols, style),
            1 => grid.erase(row, 0, col + 1, style),
            2 => grid.erase(row, 0, cols, style),
            _ => {}
        }
        self.cursor.pending_wrap = false;
    }

    fn insert_blank(&mut self, n: usize) {
        let (row, col, style) = (self.cursor.row, self.cursor.col, self.cursor.style);
        self.grid_mut().insert_cells(row, col, n, style);
        self.cursor.pending_wrap = false;
    }

    /// IL: abre `n` linhas no cursor (as de baixo descem, dentro da região).
    fn insert_lines(&mut self, n: usize) {
        let row = self.cursor.row;
        if row < self.scroll_top || row > self.scroll_bottom {
            return;
        }
        let (bottom, style) = (self.scroll_bottom, self.cursor.style);
        self.grid_mut().scroll_down(row, bottom, n, style);
        self.cursor.col = 0;
        self.cursor.pending_wrap = false;
    }

    /// DL: tira `n` linhas no cursor (as de baixo sobem, dentro da região).
    fn delete_lines(&mut self, n: usize) {
        let row = self.cursor.row;
        if row < self.scroll_top || row > self.scroll_bottom {
            return;
        }
        let (bottom, style) = (self.scroll_bottom, self.cursor.style);
        // Não vai para o histórico: só as linhas que saem pelo topo da tela vão.
        let grid = self.grid_mut();
        for _ in 0..n.min(bottom + 1 - row) {
            grid.lines.remove(row);
            grid.lines.insert(
                bottom,
                crate::grid::Line::new(grid.cols, crate::cell::Cell::blank(style)),
            );
        }
        self.cursor.col = 0;
        self.cursor.pending_wrap = false;
    }

    /// DECSTBM: região de rolagem. O cursor vai para o canto (ou o topo da região).
    fn set_scroll_region(&mut self, top: usize, bottom: usize) {
        let bottom = bottom.min(self.rows() - 1);
        if top >= bottom {
            return;
        }
        self.scroll_top = top;
        self.scroll_bottom = bottom;
        self.move_to(0, 0);
    }

    fn clear_tabs(&mut self, mode: u16) {
        match mode {
            0 => {
                let col = self.cursor.col;
                self.tabs[col] = false;
            }
            3 => self.tabs.iter_mut().for_each(|t| *t = false),
            _ => {}
        }
    }

    // ---------------------------------------------------------------------
    // Modos e perguntas
    // ---------------------------------------------------------------------

    /// SM/RM: os modos ANSI (4 = inserir, 20 = LF também volta ao começo).
    fn set_ansi_modes(&mut self, params: &[Vec<u16>], on: bool) {
        for p in params {
            match p[0] {
                4 => self.modes.insert = on,
                20 => self.modes.newline = on,
                _ => {}
            }
        }
    }

    /// DECSET/DECRST (`CSI ? N h` / `l`).
    fn set_private_modes(&mut self, params: &[Vec<u16>], on: bool) {
        for p in params {
            match p[0] {
                1 => self.modes.app_cursor = on,
                6 => {
                    self.modes.origin = on;
                    self.move_to(0, 0);
                }
                7 => self.modes.autowrap = on,
                25 => self.modes.cursor_visible = on,
                47 | 1047 => self.set_alt_screen(on, false),
                1048 if on => self.save_cursor(),
                1048 => self.restore_cursor(),
                1049 => self.set_alt_screen(on, true),
                1000 => self.set_mouse(MouseMode::Click, on),
                1002 => self.set_mouse(MouseMode::Drag, on),
                1003 => self.set_mouse(MouseMode::Motion, on),
                1004 => self.modes.focus_events = on,
                1006 => self.modes.mouse_sgr = on,
                2004 => self.modes.bracketed_paste = on,
                _ => {}
            }
        }
    }

    fn set_mouse(&mut self, mode: MouseMode, on: bool) {
        if on {
            self.modes.mouse = mode;
        } else if self.modes.mouse == mode {
            self.modes.mouse = MouseMode::Off;
        }
    }

    /// Resposta ao DECRQM: 1 = ligado, 2 = desligado, 0 = modo desconhecido.
    fn report_private_mode(&mut self, mode: u16) {
        let m = &self.modes;
        let state = match mode {
            1 => Some(m.app_cursor),
            6 => Some(m.origin),
            7 => Some(m.autowrap),
            25 => Some(m.cursor_visible),
            1049 | 1047 | 47 => Some(self.alt_screen),
            1000 => Some(m.mouse == MouseMode::Click),
            1002 => Some(m.mouse == MouseMode::Drag),
            1003 => Some(m.mouse == MouseMode::Motion),
            1004 => Some(m.focus_events),
            1006 => Some(m.mouse_sgr),
            2004 => Some(m.bracketed_paste),
            _ => None,
        };
        let value = match state {
            Some(true) => 1,
            Some(false) => 2,
            None => 0,
        };
        let reply = format!("\x1b[?{mode};{value}$y");
        self.replies.extend_from_slice(reply.as_bytes());
    }

    /// DSR: 5 = "está tudo bem?", 6 = "onde está o cursor?".
    fn device_status(&mut self, what: u16) {
        match what {
            5 => self.replies.extend_from_slice(b"\x1b[0n"),
            6 => {
                let row = if self.modes.origin {
                    self.cursor.row - self.scroll_top
                } else {
                    self.cursor.row
                };
                let reply = format!("\x1b[{};{}R", row + 1, self.cursor.col + 1);
                self.replies.extend_from_slice(reply.as_bytes());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::cell::Color;
    use crate::palette::Colors;
    use crate::terminal::{CursorShape, MouseMode, Terminal};

    fn term(cols: usize, rows: usize) -> Terminal {
        Terminal::new(cols, rows, 100, Colors::default())
    }

    fn screen(t: &Terminal) -> Vec<String> {
        t.grid().lines.iter().map(|l| l.text()).collect()
    }

    #[test]
    fn mover_o_cursor() {
        let mut t = term(10, 5);
        t.feed(b"\x1b[3;4H");
        assert_eq!((t.cursor.row, t.cursor.col), (2, 3));
        t.feed(b"\x1b[2A\x1b[10C");
        assert_eq!((t.cursor.row, t.cursor.col), (0, 9));
        t.feed(b"\x1b[H\x1b[99B\x1b[5G");
        assert_eq!((t.cursor.row, t.cursor.col), (4, 4));
    }

    #[test]
    fn apagar_tela_e_linha() {
        let mut t = term(5, 3);
        t.feed(b"aaaaa\r\nbbbbb\r\nccccc\x1b[2;3H\x1b[K");
        assert_eq!(screen(&t), ["aaaaa", "bb", "ccccc"]);
        t.feed(b"\x1b[1K");
        assert_eq!(screen(&t), ["aaaaa", "", "ccccc"]);
        t.feed(b"\x1b[J");
        assert_eq!(screen(&t), ["aaaaa", "", ""]);
        t.feed(b"\x1b[2J");
        assert_eq!(screen(&t), ["", "", ""]);
    }

    #[test]
    fn apagar_usa_o_fundo_atual() {
        let mut t = term(3, 1);
        t.feed(b"\x1b[44m\x1b[2K");
        assert_eq!(t.grid().cell(0, 2).style.bg, Color::Indexed(4));
    }

    #[test]
    fn regiao_de_rolagem_como_no_vim() {
        let mut t = term(3, 4);
        t.feed(b"a\r\nb\r\nc\r\nS");
        // Região nas 3 primeiras linhas; a barra de status (linha 4) fica parada.
        t.feed(b"\x1b[1;3r\x1b[3;1H\n");
        assert_eq!(screen(&t), ["b", "c", "", "S"]);
        // RI na primeira linha da região: o texto da região desce.
        t.feed(b"\x1b[1;1H\x1bM");
        assert_eq!(screen(&t), ["", "b", "c", "S"]);
    }

    #[test]
    fn inserir_e_apagar_linhas_e_caracteres() {
        let mut t = term(4, 3);
        t.feed(b"abcd\r\nefgh\r\nijkl\x1b[2;1H\x1b[L");
        assert_eq!(screen(&t), ["abcd", "", "efgh"]);
        t.feed(b"\x1b[M\x1b[M");
        assert_eq!(screen(&t), ["abcd", "", ""]);
        t.feed(b"\x1b[1;2H\x1b[2P");
        assert_eq!(screen(&t), ["ad", "", ""]);
        t.feed(b"\x1b[1;1H\x1b[2@");
        assert_eq!(screen(&t), ["  ad", "", ""]);
        t.feed(b"\x1b[1;1H\x1b[3X");
        assert_eq!(screen(&t), ["   d", "", ""]);
    }

    #[test]
    fn modos_do_nvim() {
        let mut t = term(4, 2);
        t.feed(b"\x1b[?1h\x1b[?2004h\x1b[?1002h\x1b[?1006h\x1b[?25l\x1b[6 q");
        assert!(t.modes.app_cursor && t.modes.bracketed_paste && t.modes.mouse_sgr);
        assert!(!t.modes.cursor_visible);
        assert_eq!(t.modes.mouse, MouseMode::Drag);
        assert_eq!(t.cursor_shape, CursorShape::Bar);
        t.feed(b"\x1b[?1002l\x1b[!p");
        assert_eq!(t.modes.mouse, MouseMode::Off);
        assert!(t.modes.cursor_visible);
    }

    #[test]
    fn respostas_ao_programa() {
        let mut t = term(10, 5);
        t.feed(b"\x1b[2;3H\x1b[6n\x1b[c\x1b[?2004$p\x1b[18t");
        assert_eq!(
            String::from_utf8_lossy(&t.replies),
            "\x1b[2;3R\x1b[?62;22c\x1b[?2004;2$y\x1b[8;5;10t"
        );
    }

    #[test]
    fn repetir_e_inserir() {
        let mut t = term(6, 1);
        t.feed(b"a\x1b[3b");
        assert_eq!(screen(&t), ["aaaa"]);
        t.feed(b"\x1b[1;1H\x1b[4hX\x1b[4l");
        assert_eq!(screen(&t), ["Xaaaa"]);
    }
}
