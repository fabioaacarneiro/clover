//! `olwm-terminal`: o terminal do olwm (regra 16). Leve, com o necessário para o
//! nvim (cores de 24 bits, tela alternativa, mouse, colar entre marcadores, formato
//! do cursor) e configurado em `~/.config/olwm/terminal.lua`.
//!
//! Uso:
//! - `olwm-terminal` — abre o shell do usuário;
//! - `olwm-terminal -e programa args...` — roda um programa (como no xterm);
//! - `olwm-terminal --working-directory PASTA` — começa nessa pasta;
//! - `olwm-terminal --write-default-config` — cria o `terminal.lua` comentado.
//!
//! O núcleo (parser, tela, teclas, pty) está na biblioteca deste crate (`lib.rs`);
//! aqui fica a janela: `view.rs` desenha, `shortcuts.rs` lê os atalhos.

mod shortcuts;
mod view;

use std::path::PathBuf;
use std::sync::mpsc;

use olwm_config::terminal::TerminalConfig;
use olwm_terminal::Terminal;
use olwm_terminal::keys::{self, MouseEvent, MouseMods};
use olwm_terminal::palette::{Colors, DEFAULT_16};
use olwm_terminal::pty::{Output, Pty, Size};
use olwm_terminal::terminal::MouseMode;
use olwm_ui::{App, Input, KeyPress, MouseButton, Ui, Waker};

use shortcuts::{Command, Shortcut};
use view::View;

/// Pontos de rolagem que valem um "clique" da rodinha.
const WHEEL_STEP: f32 = 15.0;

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
            None => (olwm_terminal::pty::user_shell(), Vec::new()),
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
            // Área de transferência: entra na subetapa 14.5.
            Command::Copy | Command::Paste => {}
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
        }
        self.wheel(input.scroll, cell, mods, program_wants_mouse);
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

/// As cores do `terminal.lua` no formato do núcleo.
fn colors_from_config(config: &TerminalConfig) -> Colors {
    let rgb = |c: olwm_config::Color| (c.r, c.g, c.b);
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
        "olwm-terminal".into()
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
        changed
    }

    fn ui(&mut self, ui: &mut Ui) {
        let scale = ui.scale();
        let input = ui.input().clone();
        {
            let (pm, text) = ui.canvas();
            self.view.cell_size(text, scale);
            let (width, height) = (pm.width(), pm.height());
            self.fit_to_window(width, height, scale);
        }
        self.keyboard(&input);
        self.mouse(&input, scale);
        if input.focus_changed && self.terminal.modes.focus_events {
            self.send(keys::focus_bytes(input.focused).to_vec());
        }
        let (pm, text) = ui.canvas();
        let no_selection = |_: usize, _: usize| false;
        self.view.draw(
            pm,
            text,
            &self.terminal,
            self.scroll,
            input.focused,
            &no_selection,
        );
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
            other => eprintln!("olwm-terminal: unknown option '{other}' (see --help)"),
        }
    }
    Some(args)
}

const HELP: &str = "\
olwm-terminal — the olwm terminal

Usage: olwm-terminal [options] [-e program args...]

  -e, --command PROGRAM ARGS...   run PROGRAM instead of your shell
  -d, --working-directory DIR     start in DIR
  --write-default-config          write the commented ~/.config/olwm/terminal.lua
  -h, --help                      show this help

Configuration: ~/.config/olwm/terminal.lua (or $OLWM_TERMINAL_CONFIG).";

fn write_default_config() {
    let Some(path) = TerminalConfig::default_path() else {
        eprintln!("olwm-terminal: cannot find the configuration folder (HOME is not set)");
        return;
    };
    match TerminalConfig::write_default(&path) {
        Ok(true) => println!("Created {}", path.display()),
        Ok(false) => println!("{} already exists (not changed)", path.display()),
        Err(e) => eprintln!("olwm-terminal: {}: {e}", path.display()),
    }
}

fn main() {
    let Some(args) = parse_args() else {
        return;
    };
    let app = TerminalApp::new(TerminalConfig::load(), args);
    if let Err(e) = olwm_ui::run(app) {
        eprintln!("olwm-terminal: {e}");
        std::process::exit(1);
    }
}
