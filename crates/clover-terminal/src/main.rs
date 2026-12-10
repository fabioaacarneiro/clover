//! `clover-terminal`: o terminal do clover (regra 16). Leve, com o necessário para o
//! nvim (cores de 24 bits, tela alternativa, mouse, colar entre marcadores, formato
//! do cursor) e configurado em `~/.config/clover/terminal.lua`.
//!
//! Uso:
//! - `clover-terminal` — abre o shell do usuário;
//! - `clover-terminal -e programa args...` — roda um programa (como no xterm);
//! - `clover-terminal --working-directory PASTA` — começa nessa pasta;
//! - `clover-terminal --write-default-config` — cria o `terminal.lua` comentado.
//!
//! O núcleo (parser, tela, teclas, pty) está na biblioteca deste crate (`lib.rs`);
//! aqui fica a janela: `view.rs` desenha, `shortcuts.rs` lê os atalhos.

mod shortcuts;
mod view;

use std::path::PathBuf;
use std::sync::mpsc;

use clover_config::terminal::TerminalConfig;
use clover_terminal::Terminal;
use clover_terminal::keys::{self, MouseEvent, MouseMods};
use clover_terminal::palette::{Colors, DEFAULT_16};
use clover_terminal::pty::{Output, Pty, Size};
use clover_terminal::selection::{self, Point, Selection};
use clover_terminal::terminal::MouseMode;
use clover_ui::{App, Input, KeyPress, MouseButton, Ui, Waker};

use shortcuts::{Command, Shortcut};
use view::View;

/// Pontos de rolagem que valem um "clique" da rodinha.
const WHEEL_STEP: f32 = 15.0;

/// Dois cliques na mesma célula dentro deste tempo = duplo clique (seleciona a palavra).
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(400);

/// O que a linha de comando pediu.
struct Args {
    /// Programa e argumentos (`None` = o shell).
    command: Option<(String, Vec<String>)>,
    directory: Option<PathBuf>,
}

struct TerminalApp {
    config: TerminalConfig,
    terminal: Terminal,
    shortcuts: Vec<(Shortcut, Command)>,
    view: View,
    args: Args,
    pty: Option<Pty>,
    output: mpsc::Receiver<Output>,
    /// A ponta do canal que vai para a thread do PTY (entregue ao iniciar).
    output_sender: Option<mpsc::Sender<Output>>,
    /// Linhas acima no histórico (0 = vendo o fim, onde o programa escreve).
    scroll: usize,
    /// Rolagem da rodinha que ainda não completou um passo.
    wheel: f32,
    /// Botão do mouse segurado, para mandar arrastos ao programa.
    held_button: Option<u8>,
    /// Última célula do mouse informada ao programa (não repetir a mesma).
    last_mouse_cell: Option<(usize, usize)>,
    /// Texto selecionado com o mouse e se o botão ainda está arrastando.
    selection: Option<Selection>,
    selecting: bool,
    /// Último clique (onde e quando), para o duplo clique.
    last_click: Option<(Point, std::time::Instant)>,
    /// Pedidos à área de transferência (atendidos no fim do quadro, pelo `Ui`).
    copy_request: Option<String>,
    paste_request: bool,
    /// Seleção do botão do meio: o texto a publicar e o pedido de colar.
    primary_request: Option<String>,
    primary_paste_request: bool,
}

impl TerminalApp {
    fn new(config: TerminalConfig, args: Args) -> TerminalApp {
        let (shortcuts, errors) = shortcuts::from_config(&config.keys);
        let mut terminal = Terminal::new(
            config.columns as usize,
            config.rows as usize,
            config.history,
            colors_from_config(&config),
        );
        // Erros do `terminal.lua` aparecem no próprio terminal, antes do shell.
        for error in config.errors.iter().chain(&errors) {
            terminal.feed(format!("\x1b[31m{error}\x1b[0m\r\n").as_bytes());
        }
        let (output_sender, output) = mpsc::channel();
        TerminalApp {
            view: View::new(&config),
            config,
            terminal,
            shortcuts,
            args,
            pty: None,
            output,
            output_sender: Some(output_sender),
            scroll: 0,
            wheel: 0.0,
            held_button: None,
            last_mouse_cell: None,
            selection: None,
            selecting: false,
            last_click: None,
            copy_request: None,
            paste_request: false,
            primary_request: None,
            primary_paste_request: false,
        }
    }

    /// Inicia o shell (ou o programa do `-e`) no PTY.
    fn start(&mut self, waker: Waker) {
        let Some(sender) = self.output_sender.take() else {
            return;
        };
        let (program, args) = match &self.args.command {
            Some(command) => command.clone(),
            None if !self.config.shell.is_empty() => (self.config.shell.clone(), Vec::new()),
            None => (clover_terminal::pty::user_shell(), Vec::new()),
        };
        let size = self.pty_size();
        let directory = self.args.directory.clone();
        match Pty::spawn(&program, &args, directory, size, sender, move || waker.wake()) {
            Ok(pty) => self.pty = Some(pty),
            Err(e) => {
                let message = format!("\x1b[31mCannot start {program}: {e}\x1b[0m\r\n");
                self.terminal.feed(message.as_bytes());
            }
        }
    }

    fn pty_size(&self) -> Size {
        Size {
            cols: self.terminal.cols() as u16,
            rows: self.terminal.rows() as u16,
            width: 0,
            height: 0,
        }
    }

    fn send(&self, bytes: Vec<u8>) {
        if let Some(pty) = &self.pty {
            pty.write(bytes);
        }
    }

    /// Manda ao programa as respostas que o terminal juntou (posição do cursor...).
    fn send_replies(&mut self) {
        let replies = std::mem::take(&mut self.terminal.replies);
        if !replies.is_empty() {
            self.send(replies);
        }
    }

    // ---------------------------------------------------------------------
    // Teclado
    // ---------------------------------------------------------------------

    fn keyboard(&mut self, input: &Input) {
        for press in &input.key_presses {
            if let Some(command) = self.shortcut_for(press) {
                self.run_command(command);
                continue;
            }
            if let Some(bytes) = keys::key_bytes(press, &self.terminal.modes) {
                // Digitar volta a vista para o fim, onde o programa está.
                self.scroll = 0;
                self.send(bytes);
            }
        }
    }

    fn shortcut_for(&self, press: &KeyPress) -> Option<Command> {
        let found = self
            .shortcuts
            .iter()
            .find(|(shortcut, _)| shortcut.matches(press));
        found.map(|(_, command)| *command)
    }

    fn run_command(&mut self, command: Command) {
        let page = self.terminal.rows().saturating_sub(1).max(1);
        match command {
            Command::FontBigger => self.view.zoom += 1.0,
            Command::FontSmaller => self.view.zoom -= 1.0,
            Command::FontReset => self.view.zoom = 0.0,
            Command::ScrollUp => self.scroll_view(page as isize),
            Command::ScrollDown => self.scroll_view(-(page as isize)),
            Command::NewWindow => self.new_window(),
            Command::Copy => {
                if let Some(selection) = self.selection {
                    self.copy_request = Some(selection.text(self.terminal.grid()));
                }
            }
            Command::Paste => self.paste_request = true,
        }
    }

    /// Rola a vista do histórico (`lines` > 0 = para cima).
    fn scroll_view(&mut self, lines: isize) {
        let history = self.terminal.grid().history.len();
        let scroll = self.scroll as isize + lines;
        self.scroll = scroll.clamp(0, history as isize) as usize;
    }

    /// Outra janela do terminal, na pasta atual do shell.
    fn new_window(&self) {
        let Ok(exe) = std::env::current_exe() else {
            return;
        };
        let mut command = std::process::Command::new(exe);
        if let Some(dir) = self.pty.as_ref().and_then(Pty::current_dir) {
            command.arg("--working-directory").arg(dir);
        }
        let _ = command.spawn();
    }

    // ---------------------------------------------------------------------
    // Mouse
    // ---------------------------------------------------------------------

    fn mouse(&mut self, input: &Input, scale: f64) {
        let Some((x, y)) = input.pointer else {
            return;
        };
        let (px, py) = ((x as f64 * scale) as f32, (y as f64 * scale) as f32);
        let cell = self
            .view
            .cell_at(px, py, scale, self.terminal.cols(), self.terminal.rows());
        let mods = MouseMods {
            shift: input.shift,
            alt: input.alt,
            ctrl: input.ctrl,
        };
        // Shift deixa o mouse com o terminal mesmo quando o programa o pediu.
        let program_wants_mouse = self.terminal.modes.mouse != MouseMode::Off && !input.shift;
        if program_wants_mouse {
            self.report_mouse(input, cell, mods);
        } else {
            self.select_with_mouse(input, cell);
        }
        self.wheel(input.scroll, cell, mods, program_wants_mouse);
    }

    /// Seleção de texto: apertar e arrastar seleciona; duplo clique pega a palavra;
    /// um clique simples desfaz a seleção. O que fica selecionado vira a seleção do
    /// botão do meio; o clique do meio cola a seleção (deste ou de outro app).
    fn select_with_mouse(&mut self, input: &Input, (col, row): (usize, usize)) {
        let line = selection::absolute_row(self.terminal.grid(), row, self.scroll);
        let point = Point { line, col };
        for event in &input.buttons {
            match (event.button, event.pressed) {
                (MouseButton::Left, true) => {
                    self.start_selection(point);
                    // Duplo clique: a palavra já está selecionada.
                    if !self.selecting {
                        self.publish_primary();
                    }
                }
                (MouseButton::Left, false) => {
                    self.selecting = false;
                    self.publish_primary();
                    if self.selection.is_some_and(|s| s.is_empty()) {
                        self.selection = None;
                    }
                }
                (MouseButton::Middle, true) => self.primary_paste_request = true,
                _ => {}
            }
        }
        if self.selecting
            && input.button_down
            && let Some(selection) = &mut self.selection
        {
            selection.head = point;
        }
    }

    /// Publica o texto selecionado como a seleção do botão do meio.
    fn publish_primary(&mut self) {
        if let Some(text) = selection::primary_text(self.selection, self.terminal.grid()) {
            self.primary_request = Some(text);
        }
    }

    fn start_selection(&mut self, point: Point) {
        let now = std::time::Instant::now();
        let double = self
            .last_click
            .is_some_and(|(at, when)| at == point && now.duration_since(when) < DOUBLE_CLICK);
        self.last_click = Some((point, now));
        if double {
            self.selection = Some(selection::word_at(self.terminal.grid(), point));
            self.selecting = false;
        } else {
            self.selection = Some(Selection {
                anchor: point,
                head: point,
            });
            self.selecting = true;
        }
    }

    /// Cliques e movimentos para o programa (nvim com `mouse=a`, htop...).
    fn report_mouse(&mut self, input: &Input, cell: (usize, usize), mods: MouseMods) {
        let sgr = self.terminal.modes.mouse_sgr;
        for event in &input.buttons {
            let button = match event.button {
                MouseButton::Left => 0,
                MouseButton::Middle => 1,
                MouseButton::Right => 2,
            };
            let mouse_event = if event.pressed {
                self.held_button = Some(button);
                MouseEvent::Press(button)
            } else {
                self.held_button = None;
                MouseEvent::Release(button)
            };
            self.send(keys::mouse_bytes(mouse_event, cell.0, cell.1, mods, sgr));
            self.last_mouse_cell = Some(cell);
        }
        let moved = self.last_mouse_cell != Some(cell);
        let wants_motion = match self.terminal.modes.mouse {
            MouseMode::Drag => self.held_button.is_some(),
            MouseMode::Motion => true,
            _ => false,
        };
        if moved && wants_motion {
            let event = MouseEvent::Motion(self.held_button);
            self.send(keys::mouse_bytes(event, cell.0, cell.1, mods, sgr));
            self.last_mouse_cell = Some(cell);
        }
    }

    /// A rodinha: para o programa (se ele pediu o mouse), setas na tela alternativa
    /// (o less e o man rolam assim), ou o histórico.
    fn wheel(&mut self, amount: f32, cell: (usize, usize), mods: MouseMods, program_wants_mouse: bool) {
        self.wheel += amount;
        let steps = (self.wheel / WHEEL_STEP).trunc();
        if steps == 0.0 {
            return;
        }
        self.wheel -= steps * WHEEL_STEP;
        let up = steps < 0.0;
        let count = steps.abs() as usize;
        let sgr = self.terminal.modes.mouse_sgr;
        for _ in 0..count {
            if program_wants_mouse {
                let event = if up {
                    MouseEvent::WheelUp
                } else {
                    MouseEvent::WheelDown
                };
                self.send(keys::mouse_bytes(event, cell.0, cell.1, mods, sgr));
            } else if self.terminal.alt_screen {
                let arrow = if up { 0xff52 } else { 0xff54 };
                let press = KeyPress {
                    keysym: arrow,
                    ..KeyPress::default()
                };
                for _ in 0..self.config.scroll_lines {
                    if let Some(bytes) = keys::key_bytes(&press, &self.terminal.modes) {
                        self.send(bytes);
                    }
                }
            } else {
                let lines = self.config.scroll_lines as isize;
                self.scroll_view(if up { lines } else { -lines });
            }
        }
    }

    /// Ajusta a grade ao tamanho da janela (e avisa o programa).
    fn fit_to_window(&mut self, width: u32, height: u32, scale: f64) {
        let (cols, rows) = self.view.grid_size(width, height, scale);
        if (cols, rows) == (self.terminal.cols(), self.terminal.rows()) {
            return;
        }
        self.terminal.resize(cols, rows);
        self.scroll = self.scroll.min(self.terminal.grid().history.len());
        if let Some(pty) = &self.pty {
            pty.resize(self.pty_size());
        }
    }
}

impl TerminalApp {
    /// Copiar e colar (e a seleção do botão do meio): os pedidos deste quadro e o
    /// texto colado que chegou.
    fn clipboard(&mut self, ui: &mut Ui, input: &Input) {
        if let Some(text) = self.copy_request.take() {
            ui.copy(&text);
        }
        if std::mem::take(&mut self.paste_request) {
            ui.request_paste();
        }
        if let Some(text) = self.primary_request.take() {
            ui.set_primary(&text);
        }
        if std::mem::take(&mut self.primary_paste_request) {
            ui.request_primary_paste();
        }
        // Os dois colam do mesmo jeito (com os marcadores do bracketed paste).
        for text in [&input.pasted, &input.primary_pasted].into_iter().flatten() {
            self.scroll = 0;
            self.send(keys::paste_bytes(text, self.terminal.modes.bracketed_paste));
        }
    }
}

/// As cores do `terminal.lua` no formato do núcleo.
fn colors_from_config(config: &TerminalConfig) -> Colors {
    let rgb = |c: clover_config::Color| (c.r, c.g, c.b);
    let mut base = DEFAULT_16;
    for (slot, color) in base.iter_mut().zip(&config.colors.palette) {
        *slot = rgb(*color);
    }
    Colors {
        base,
        foreground: rgb(config.colors.foreground),
        background: rgb(config.colors.background),
        cursor: rgb(config.colors.cursor),
    }
}

impl App for TerminalApp {
    fn title(&self) -> String {
        if self.terminal.title.is_empty() {
            "Terminal".into()
        } else {
            self.terminal.title.clone()
        }
    }

    fn app_id(&self) -> String {
        "clover-terminal".into()
    }

    /// Tamanho inicial pelo número de colunas e linhas do `terminal.lua` (a largura
    /// da célula é estimada; a grade se ajusta ao tamanho que a janela tiver).
    fn size(&self) -> (u32, u32) {
        let font = self.config.font_size;
        let cell_w = font * 0.6;
        let cell_h = font * self.config.line_height;
        let pad = self.config.padding as f32 * 2.0;
        let w = self.config.columns as f32 * cell_w + pad;
        let h = self.config.rows as f32 * cell_h + pad;
        (w.ceil() as u32, h.ceil() as u32)
    }

    fn set_waker(&mut self, waker: Waker) {
        self.start(waker);
    }

    /// Lê o que o programa escreveu. Devolve `true` se a tela mudou.
    fn tick(&mut self) -> bool {
        let mut changed = false;
        while let Ok(output) = self.output.try_recv() {
            match output {
                Output::Bytes(bytes) => {
                    self.terminal.feed(&bytes);
                    changed = true;
                }
                // O shell terminou: fecha a janela, como os outros terminais.
                Output::Closed => {
                    if let Some(pty) = &mut self.pty {
                        pty.reap();
                    }
                    std::process::exit(0);
                }
            }
        }
        self.send_replies();
        // O programa pediu para copiar (OSC 52, o `"+y` do nvim).
        if let Some(text) = self.terminal.copy_request.take() {
            self.copy_request = Some(text);
            changed = true;
        }
        changed
    }

    fn ui(&mut self, ui: &mut Ui) {
        let scale = ui.scale();
        let input = ui.input().clone();
        {
            let (list, text) = ui.canvas();
            self.view.cell_size(text, scale);
            let (width, height) = (list.width, list.height);
            self.fit_to_window(width, height, scale);
        }
        self.keyboard(&input);
        self.mouse(&input, scale);
        if input.focus_changed && self.terminal.modes.focus_events {
            self.send(keys::focus_bytes(input.focused).to_vec());
        }
        self.clipboard(ui, &input);
        let grid = self.terminal.grid();
        let scroll = self.scroll;
        let current = self.selection.filter(|s| !s.is_empty());
        let is_selected = |row: usize, col: usize| {
            let line = selection::absolute_row(grid, row, scroll);
            current.is_some_and(|s| s.contains(line, col))
        };
        let (list, text) = ui.canvas();
        self.view
            .draw(list, text, &self.terminal, scroll, input.focused, &is_selected);
    }
}

/// Lê a linha de comando. Devolve `None` se já fez o que foi pedido (ajuda, criar
/// o arquivo de configuração).
fn parse_args() -> Option<Args> {
    let mut args = Args {
        command: None,
        directory: None,
    };
    let mut rest = std::env::args().skip(1);
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-e" | "--command" => {
                let program = rest.next()?;
                args.command = Some((program, rest.collect()));
                break;
            }
            "--working-directory" | "-d" => args.directory = rest.next().map(PathBuf::from),
            "--write-default-config" => {
                write_default_config();
                return None;
            }
            "-h" | "--help" => {
                println!("{HELP}");
                return None;
            }
            other => eprintln!("clover-terminal: unknown option '{other}' (see --help)"),
        }
    }
    Some(args)
}

const HELP: &str = "\
clover-terminal — the clover terminal

Usage: clover-terminal [options] [-e program args...]

  -e, --command PROGRAM ARGS...   run PROGRAM instead of your shell
  -d, --working-directory DIR     start in DIR
  --write-default-config          write the commented ~/.config/clover/terminal.lua
  -h, --help                      show this help

Configuration: ~/.config/clover/terminal.lua (or $CLOVER_TERMINAL_CONFIG).";

fn write_default_config() {
    let Some(path) = TerminalConfig::default_path() else {
        eprintln!("clover-terminal: cannot find the configuration folder (HOME is not set)");
        return;
    };
    match TerminalConfig::write_default(&path) {
        Ok(true) => println!("Created {}", path.display()),
        Ok(false) => println!("{} already exists (not changed)", path.display()),
        Err(e) => eprintln!("clover-terminal: {}: {e}", path.display()),
    }
}

fn main() {
    let Some(args) = parse_args() else {
        return;
    };
    let app = TerminalApp::new(TerminalConfig::load(), args);
    if let Err(e) = clover_ui::run(app) {
        eprintln!("clover-terminal: {e}");
        std::process::exit(1);
    }
}
