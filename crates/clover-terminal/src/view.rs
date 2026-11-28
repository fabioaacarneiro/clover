//! Desenho da grade do terminal: o fundo de cada célula, o caractere (de um cache
//! de máscaras: cada caractere é desenhado pela fonte uma vez só), sublinhado,
//! riscado e o cursor.
//!
//! Tudo em pixels da tela (já com a escala HiDPI). Visual flat (regra 7): sem
//! cantos arredondados, sem transparência, cursor sem piscar.

use std::collections::HashMap;
use std::sync::Arc;

use clover_config::terminal::TerminalConfig;
use clover_draw::Color;
use clover_draw::draw_list::DrawList;
use clover_draw::text::{CellFont, GlyphMask, Text};
use clover_terminal::Terminal;
use clover_terminal::cell::{Cell, Style};
use clover_terminal::palette::Rgb;
use clover_terminal::terminal::CursorShape;

/// Tamanho de uma célula em pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CellSize {
    pub width: i32,
    pub height: i32,
}

/// Qual máscara de caractere está no cache.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GlyphKey {
    c: char,
    bold: bool,
    italic: bool,
}

pub struct View {
    family: String,
    /// Tamanho da fonte do `terminal.lua` e o ajuste do usuário (Ctrl+mais/menos).
    base_size: f32,
    pub zoom: f32,
    line_height: f32,
    /// Espaço em volta do texto (pontos).
    pub padding: f32,
    bold_is_bright: bool,
    /// Desenhar os trechos de símbolos de uma vez (ver `ligature.rs`).
    ligatures: bool,
    selection: Rgb,
    /// O formato do cursor quando o programa não pede outro.
    default_cursor: CursorShape,
    /// A escala e o tamanho da fonte com que o cache foi feito.
    made_for: (f64, f32),
    cell: CellSize,
    /// As máscaras já desenhadas, cada uma com um número único (a placa de vídeo
    /// guarda cada máscara uma vez só, pelo número).
    cache: HashMap<GlyphKey, (u64, Arc<GlyphMask>)>,
    /// Os trechos de símbolos já desenhados (texto, negrito, itálico).
    run_cache: HashMap<(String, bool, bool), (u64, Arc<GlyphMask>)>,
    /// O próximo número de máscara (nunca se repete, nem depois de limpar o cache).
    next_mask: u64,
}

impl View {
    pub fn new(config: &TerminalConfig) -> View {
        let default_cursor = match config.cursor.as_str() {
            "bar" => CursorShape::Bar,
            "underline" => CursorShape::Underline,
            _ => CursorShape::Block,
        };
        let s = config.colors.selection;
        View {
            family: config.font.clone(),
            base_size: config.font_size.clamp(4.0, 200.0),
            zoom: 0.0,
            line_height: config.line_height.clamp(0.8, 3.0),
            padding: config.padding as f32,
            bold_is_bright: config.bold_is_bright,
            ligatures: config.ligatures,
            selection: (s.r, s.g, s.b),
            default_cursor,
            made_for: (0.0, 0.0),
            cell: CellSize { width: 1, height: 1 },
            cache: HashMap::new(),
            run_cache: HashMap::new(),
            next_mask: 1,
        }
    }

    /// Um número de máscara novo.
    fn new_mask_id(&mut self) -> u64 {
        self.next_mask += 1;
        self.next_mask
    }

    /// Tamanho da fonte em pixels de tela.
    fn font_size(&self, scale: f64) -> f32 {
        (self.base_size + self.zoom).max(4.0) * scale as f32
    }

    /// A fonte de uma célula (na escala com que o cache foi feito).
    fn font(&self, bold: bool, italic: bool) -> CellFont<'_> {
        CellFont {
            family: &self.family,
            size: self.made_for.1,
            line_height: self.cell.height as f32,
            bold,
            italic,
        }
    }

    /// O tamanho da célula (medido na fonte; refeito se a escala ou a fonte mudar).
    pub fn cell_size(&mut self, text: &mut Text, scale: f64) -> CellSize {
        let size = self.font_size(scale);
        if self.made_for != (scale, size) {
            self.made_for = (scale, size);
            self.cache.clear();
            self.run_cache.clear();
            self.cell.height = (size * self.line_height).round().max(1.0) as i32;
            let font = self.font(false, false);
            self.cell.width = text.cell_width(&font).round().max(1.0) as i32;
        }
        self.cell
    }

    /// Padding em pixels.
    pub fn padding_px(&self, scale: f64) -> i32 {
        (self.padding as f64 * scale).round() as i32
    }

    /// Quantas colunas e linhas cabem em `width × height` pixels.
    pub fn grid_size(&self, width: u32, height: u32, scale: f64) -> (usize, usize) {
        let pad = self.padding_px(scale) * 2;
        let cols = (width as i32 - pad).max(0) / self.cell.width;
        let rows = (height as i32 - pad).max(0) / self.cell.height;
        (cols.max(1) as usize, rows.max(1) as usize)
    }

    /// A célula (coluna, linha) sob um ponto da janela em pixels.
    pub fn cell_at(&self, x: f32, y: f32, scale: f64, cols: usize, rows: usize) -> (usize, usize) {
        let pad = self.padding_px(scale) as f32;
        let col = ((x - pad) / self.cell.width as f32).max(0.0) as usize;
        let row = ((y - pad) / self.cell.height as f32).max(0.0) as usize;
        (col.min(cols - 1), row.min(rows - 1))
    }

    /// Desenha a tela inteira, na escala do último `cell_size`. `scroll`: linhas
    /// acima no histórico (0 = o fim). `selected(row, col)` diz se a célula está
    /// selecionada.
    pub fn draw(
        &mut self,
        list: &mut DrawList,
        text: &mut Text,
        terminal: &Terminal,
        scroll: usize,
        focused: bool,
        selected: &dyn Fn(usize, usize) -> bool,
    ) {
        let scale = self.made_for.0;
        let cell = self.cell;
        let pad = self.padding_px(scale);
        let background = color(terminal.colors.background);
        list.rect(0, 0, list.width as i32, list.height as i32, background);
        let grid = terminal.grid();
        for row in 0..grid.rows {
            let line = grid.view_line(row, scroll);
            let y = pad + row as i32 * cell.height;
            let runs = if self.ligatures {
                clover_terminal::ligature::runs(&line.cells)
            } else {
                Vec::new()
            };
            for (col, c) in line.cells.iter().enumerate() {
                // A metade direita de um caractere largo: a esquerda já desenhou.
                if c.width == 0 {
                    continue;
                }
                let x = pad + col as i32 * cell.width;
                let (fg, mut bg) = self.cell_colors(terminal, &c.style);
                if selected(row, col) {
                    bg = self.selection;
                }
                if bg != terminal.colors.background {
                    let width = c.width as i32 * cell.width;
                    list.rect(x, y, width, cell.height, color(bg));
                }
                if fg == bg {
                    continue;
                }
                // Num trecho de ligadura, o começo desenha o trecho inteiro; as outras
                // células só as linhas (sublinhado, riscado).
                match runs.iter().find(|run| run.contains(&col)) {
                    Some(run) if run.start == col => {
                        self.draw_run(list, text, &line.cells[run.clone()], x, y, fg);
                        self.draw_lines(list, c, x, y, fg);
                    }
                    Some(_) => self.draw_lines(list, c, x, y, fg),
                    None => self.draw_text(list, text, c, x, y, fg),
                }
            }
        }
        if scroll == 0 && terminal.modes.cursor_visible {
            self.draw_cursor(list, text, terminal, focused, scale);
        }
    }

    /// As cores de uma célula (texto, fundo), com negrito claro, apagado e invertido.
    fn cell_colors(&self, terminal: &Terminal, style: &Style) -> (Rgb, Rgb) {
        let mut fg_color = style.fg;
        if self.bold_is_bright
            && style.bold
            && let clover_terminal::cell::Color::Indexed(i @ 0..=7) = fg_color
        {
            fg_color = clover_terminal::cell::Color::Indexed(i + 8);
        }
        let mut fg = terminal.rgb(fg_color, true);
        let mut bg = terminal.rgb(style.bg, false);
        if style.inverse {
            std::mem::swap(&mut fg, &mut bg);
        }
        if style.dim {
            fg = mix(fg, bg);
        }
        if style.hidden {
            fg = bg;
        }
        (fg, bg)
    }

    /// O caractere de uma célula e as linhas (sublinhado, riscado).
    fn draw_text(&mut self, list: &mut DrawList, text: &mut Text, c: &Cell, x: i32, y: i32, fg: Rgb) {
        if c.c != ' ' {
            self.draw_glyph(list, text, c, x, y, fg);
        }
        self.draw_lines(list, c, x, y, fg);
    }

    /// Um trecho de símbolos desenhado de uma vez (ligaduras), do cache.
    fn draw_run(&mut self, list: &mut DrawList, text: &mut Text, cells: &[Cell], x: i32, y: i32, fg: Rgb) {
        let style = cells[0].style;
        let content: String = cells.iter().map(|c| c.c).collect();
        let key = (content, style.bold, style.italic);
        if !self.run_cache.contains_key(&key) {
            let font = self.font(style.bold, style.italic);
            let mask = text.text_mask(&key.0, &font);
            let id = self.new_mask_id();
            self.run_cache.insert(key.clone(), (id, Arc::new(mask)));
        }
        let (id, mask) = &self.run_cache[&key];
        list.mask(x, y, *id, mask.clone(), color(fg));
    }

    /// O sublinhado e o riscado de uma célula.
    fn draw_lines(&mut self, list: &mut DrawList, c: &Cell, x: i32, y: i32, fg: Rgb) {
        let width = c.width as i32 * self.cell.width;
        let thickness = self.made_for.0.round().max(1.0) as i32;
        if c.style.underline {
            list.rect(
                x,
                y + self.cell.height - 2 * thickness,
                width,
                thickness,
                color(fg),
            );
        }
        if c.style.strikethrough {
            list.rect(x, y + self.cell.height / 2, width, thickness, color(fg));
        }
    }

    /// O caractere da célula, de uma máscara do cache (desenhada na primeira vez).
    fn draw_glyph(&mut self, list: &mut DrawList, text: &mut Text, c: &Cell, x: i32, y: i32, fg: Rgb) {
        let key = GlyphKey {
            c: c.c,
            bold: c.style.bold,
            italic: c.style.italic,
        };
        if !self.cache.contains_key(&key) {
            // Molduras, blocos e setas do powerline: desenhados no tamanho exato da
            // célula; o resto, pela fonte.
            let (width, height) = (self.cell.width as usize, self.cell.height as usize);
            let mask = match clover_terminal::boxdraw::mask(c.c, width, height) {
                Some(mask) => mask,
                None => {
                    let font = self.font(c.style.bold, c.style.italic);
                    text.glyph_mask(c.c, &font)
                }
            };
            let id = self.new_mask_id();
            self.cache.insert(key, (id, Arc::new(mask)));
        }
        let (id, mask) = &self.cache[&key];
        list.mask(x, y, *id, mask.clone(), color(fg));
    }

    fn draw_cursor(
        &mut self,
        list: &mut DrawList,
        text: &mut Text,
        terminal: &Terminal,
        focused: bool,
        scale: f64,
    ) {
        let cursor = terminal.cursor;
        let pad = self.padding_px(scale);
        let x = pad + cursor.col as i32 * self.cell.width;
        let y = pad + cursor.row as i32 * self.cell.height;
        let cursor_color = terminal.colors.cursor;
        let thickness = (2.0 * scale).round().max(1.0) as i32;
        let cell = *terminal.grid().cell(cursor.row, cursor.col);
        let width = cell.width.max(1) as i32 * self.cell.width;
        // O programa pede um formato; sem pedido (bloco), vale o do `terminal.lua`.
        let shape = match terminal.cursor_shape {
            CursorShape::Block => self.default_cursor,
            other => other,
        };
        if !focused {
            // Sem foco: só o contorno (como nos outros terminais).
            list.stroke(x, y, width, self.cell.height, 1, color(cursor_color));
            return;
        }
        match shape {
            CursorShape::Block => {
                list.rect(x, y, width, self.cell.height, color(cursor_color));
                if cell.c != ' ' {
                    let text_color = terminal.colors.background;
                    self.draw_glyph(list, text, &cell, x, y, text_color);
                }
            }
            CursorShape::Bar => list.rect(x, y, thickness, self.cell.height, color(cursor_color)),
            CursorShape::Underline => {
                let bottom = y + self.cell.height - thickness;
                list.rect(x, bottom, width, thickness, color(cursor_color));
            }
        }
    }
}

fn color((r, g, b): Rgb) -> Color {
    Color::rgb(r, g, b)
}

/// Meio caminho entre duas cores (texto "apagado", SGR 2).
fn mix(a: Rgb, b: Rgb) -> Rgb {
    let half = |x: u8, y: u8| ((x as u16 + y as u16) / 2) as u8;
    (half(a.0, b.0), half(a.1, b.1), half(a.2, b.2))
}
