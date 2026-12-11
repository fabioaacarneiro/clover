//! clover: compositor Wayland com modo float (Windows 10) e tiling (i3).
//!
//! Onde está o quê:
//! - `state.rs`: a struct `Clover`, com todo o estado;
//! - `backend/`: onde desenhar (janela, sem tela);
//! - `handlers/`: respostas aos protocolos Wayland (pedidos dos apps);
//! - `input.rs` + `bindings.rs`: teclado (atalhos) e mouse;
//! - `actions.rs`: o que cada atalho faz;
//! - `window_data.rs`: o que o clover guarda em cada janela;
//! - `decorations.rs`: barra de título, borda e "onde o mouse está";
//! - `float_ops.rs`: mover, maximizar, minimizar... no modo float;
//! - `grabs.rs`: arrastar e redimensionar com o mouse;
//! - `switcher.rs`: `Alt+Tab` com a lista na tela;
//! - `snap.rs`: Aero Snap (encaixar nas metades e quartos da tela);
//! - `tiling.rs`: a árvore de containers do modo tiling (i3), só lógica;
//! - `tiling_ops.rs`: aplica a árvore às janelas, ações do i3, barras do tiling;
//! - `workspaces.rs`: workspaces 1 a 10;

//! - `render.rs`: o que desenhar em cada quadro;
//! - `panel.rs`: o painel (barra de tarefas do Windows 10);
//! - `calendar.rs` + `calendar_grid.rs`: o calendário do relógio;
//! - `system_status.rs` + `volume_flyout.rs`: indicadores do painel e o controle de volume;
//! - `start_menu.rs` + `start_menu_layout.rs`: o menu Iniciar;
//! - `wallpaper.rs`: o papel de parede (um por monitor ou panorâmico);
//! - `outputs.rs`: regras dos monitores (resolução, posição), sem hardware;
//! - `cursor.rs`: a seta do mouse na sessão de verdade;
//! - `xwayland.rs`: apps X11 pelo xwayland-satellite;
//! - `desktop_icons.rs`: um `clover-desktop` (a área de trabalho com ícones) por monitor;
//! - `lock.rs`: o bloqueio de tela (senha pelo PAM);
//! - `config_watch.rs`: relê o `config.lua` quando o arquivo muda;
//! - `debug.rs`: comandos para os testes automáticos.

mod action_center;
mod actions;
mod backend;
mod battery_flyout;
mod bindings;
mod calendar;
mod calendar_grid;
mod capture;
mod config_watch;
mod cursor;
mod debug;
mod decorations;
mod desktop_icons;
mod float_ops;
mod grabs;
mod handlers;
mod hardware_keys;
mod idle;
mod input;
mod list_render;
mod lock;
mod network_flyout;
mod notifications;
mod osd;
mod outputs;
mod panel;
mod popups;
mod render;
mod screencopy_logic;
// Funções puras dos prints, usadas a partir da subetapa 18.2 (teclas de print).
#[allow(dead_code)]
mod screenshot;
mod session_env;
mod snap;
mod start_menu;
mod start_menu_layout;
mod state;
mod switcher;
mod system_menu;
mod system_status;
mod tiling;
mod tiling_ops;
mod tray;
mod tray_overflow;
mod volume_flyout;

mod wallpaper;
mod window_data;
mod workspaces;
mod xwayland;

use std::process::ExitCode;

use clover_config::Config;
use smithay::reexports::{calloop::EventLoop, wayland_server::Display};

use crate::backend::{Backend, CalloopData, drm, headless, winit};
use crate::state::Clover;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("clover {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_help();
        return ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--write-default-config") {
        return write_default_config();
    }
    if args.iter().any(|a| a == "--check-config") {
        return check_config();
    }

    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("clover=info,smithay=warn"));
    // Cores só no terminal: na sessão o log vai para um arquivo (ver `clover-session`).
    use std::io::IsTerminal;
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(std::io::stderr().is_terminal())
        .init();

    let kind = choose_backend(&args);
    match run(kind) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("clover: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Onde rodar.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BackendKind {
    Winit,
    Headless,
    Drm,
}

/// `--winit`, `--headless` ou `--drm`; sem nada: dentro de outro desktop vira janela,
/// num console de texto vira a sessão de verdade.
fn choose_backend(args: &[String]) -> BackendKind {
    if args.iter().any(|a| a == "--headless") {
        return BackendKind::Headless;
    }
    if args.iter().any(|a| a == "--winit") {
        return BackendKind::Winit;
    }
    if args.iter().any(|a| a == "--drm") {
        return BackendKind::Drm;
    }
    let inside_desktop =
        std::env::var_os("WAYLAND_DISPLAY").is_some() || std::env::var_os("DISPLAY").is_some();
    if inside_desktop {
        BackendKind::Winit
    } else {
        BackendKind::Drm
    }
}

fn run(kind: BackendKind) -> Result<(), Box<dyn std::error::Error>> {
    let greeter = std::env::args().any(|a| a == "--greeter");
    let mut config = Config::load();
    if greeter {
        // Tela de login: nada de painel.
        config.panel.enabled = false;
    }
    let mut event_loop: EventLoop<CalloopData> = EventLoop::try_new()?;
    let display: Display<Clover> = Display::new()?;
    let mut state = Clover::new(&mut event_loop, display, config);
    state.greeter = greeter;
    state.start_idle_timer();
    let mut data = CalloopData {
        state,
        backend: Backend::None,
    };
    match kind {
        BackendKind::Headless => headless::init(&mut event_loop, &mut data)?,
        BackendKind::Winit => winit::init(&mut event_loop, &mut data)?,
        BackendKind::Drm => drm::init(&mut event_loop, &mut data)?,
    }

    tracing::info!(
        "clover {} on WAYLAND_DISPLAY={}",
        env!("CARGO_PKG_VERSION"),
        data.state.socket_name.to_string_lossy()
    );
    // Os apps abertos pelo clover recebem o WAYLAND_DISPLAY dele em `spawn`.
    debug::init(&mut event_loop, &data.state.socket_name);
    config_watch::init(&mut event_loop, data.state.config.path.clone());
    panel::start_clock(&mut event_loop);
    calendar::start_ticker(&mut event_loop);
    system_status::start(&mut event_loop);
    lock::init(&mut event_loop, &mut data.state);
    network_flyout::init(&mut event_loop, &mut data.state);

    data.state.start_xwayland();
    // A área de trabalho com ícones: um `clover-desktop` por monitor (D27).
    desktop_icons::init(&mut event_loop, &data.state);
    // A bandeja (na tela de login não há painel).
    if !data.state.greeter {
        tray::start(&mut event_loop, &mut data.state, matches!(kind, BackendKind::Drm));
        // O servidor de notificações liga junto com a bandeja (D26).
        let test_bus = std::env::var("CLOVER_TRAY").as_deref() == Ok("1");
        if matches!(kind, BackendKind::Drm) || test_bus {
            notifications::start(&mut event_loop, &mut data.state);
        }
    }
    // Sessão de verdade: os apps iniciados pelo D-Bus/systemd (gnome-terminal e outros
    // apps GNOME) precisam saber onde está a tela do clover.
    if matches!(kind, BackendKind::Drm) && !data.state.greeter {
        session_env::publish(
            &data.state.socket_name.to_string_lossy(),
            data.state.x11_display.as_deref(),
        );
        // O agente do polkit (D22): a janela que pede a senha de administrador. Se
        // outro agente já estiver registrado, ele só termina.
        data.state
            .spawn("command -v clover-polkit-agent >/dev/null && exec clover-polkit-agent");
    }
    if !data.state.greeter {
        for cmd in data.state.config.autostart.clone() {
            data.state.spawn(&cmd);
        }
    }
    // `clover --winit -c foot`: abre comandos ao iniciar (testes e desenvolvimento).
    let mut commands = Vec::new();
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        if (a == "-c" || a == "--command")
            && let Some(cmd) = it.next()
        {
            commands.push(cmd);
        }
    }
    if data.state.greeter {
        // Tela de login: só ela (o comando dado ou `clover-greeter`); o clover termina junto.
        let cmd = commands
            .first()
            .cloned()
            .unwrap_or_else(|| "clover-greeter".into());
        data.state.greeter_pid = data.state.spawn_child(&cmd);
        if data.state.greeter_pid.is_none() {
            return Err(format!("greeter: cannot start '{cmd}'").into());
        }
    } else {
        for cmd in &commands {
            data.state.spawn(cmd);
        }
    }

    event_loop.run(None, &mut data, |data| {
        // Recolhe os apps que terminaram (sem zumbis).
        loop {
            let pid = unsafe { libc::waitpid(-1, std::ptr::null_mut(), libc::WNOHANG) };
            if pid <= 0 {
                break;
            }
            data.state.desktop_apps.exited(pid as u32);
            // A tela de login terminou (o greetd vai abrir a sessão escolhida).
            if data.state.greeter_pid == Some(pid as u32) {
                tracing::info!("greeter finished");
                data.state.loop_signal.stop();
            }
        }
        data.state.space.refresh();
        data.state.popups.cleanup();
        let _ = data.state.display_handle.flush_clients();
        if let Backend::Drm(_) = &data.backend {
            if std::mem::take(&mut data.state.config_reloaded) {
                drm::config_changed(data);
            }
            drm::render(data);
        }
        if let Backend::Winit(w) = &data.backend {
            if data.state.screenshot_request.is_some() {
                // Captura pedida: desenha já (o desktop por baixo pode não pedir quadros
                // com a janela do clover escondida).
                winit::render(data);
            } else if data.state.dirty {
                w.backend.window().request_redraw();
            }
        }
    })?;
    Ok(())
}

fn print_help() {
    println!(
        "clover {} — Wayland compositor (float: Windows 10 style, tiling: i3 style)

Usage: clover [options]
  --winit                 run inside a window of the current desktop
  --headless              draw off-screen on the GPU (automated tests)
  --drm                   run as the real session on the monitors (from a text console)
  --greeter               login screen mode (for greetd): runs clover-greeter full screen
  -c, --command CMD       run CMD after starting (can be repeated)
  --write-default-config  write the commented ~/.config/clover/config.lua
  --check-config          check the configuration file and key bindings
  -V, --version           show the version
  -h, --help              show this help

Environment: CLOVER_CONFIG=path overrides the configuration file.",
        env!("CARGO_PKG_VERSION")
    );
}

/// `clover --write-default-config`: cria o `config.lua` comentado, se ainda não existir.
fn write_default_config() -> ExitCode {
    let Some(path) = Config::default_path() else {
        eprintln!("clover: cannot find the configuration directory (HOME is not set)");
        return ExitCode::FAILURE;
    };
    // O terminal.lua vai junto (se ainda não existir).
    if let Ok(true) =
        clover_config::terminal::TerminalConfig::write_default(&path.with_file_name("terminal.lua"))
    {
        println!("Wrote {}", path.with_file_name("terminal.lua").display());
    }
    match Config::write_default(&path) {
        Ok(true) => println!(
            "Wrote {} (all options: config-reference.lua next to it)",
            path.display()
        ),
        Ok(false) => println!(
            "{} already exists; updated config-reference.lua next to it",
            path.display()
        ),
        Err(e) => {
            eprintln!("clover: {}: {e}", path.display());
            return ExitCode::FAILURE;
        }
    }
    ExitCode::SUCCESS
}

/// `clover --check-config`: carrega o arquivo e mostra os problemas (inclusive atalhos).
fn check_config() -> ExitCode {
    let cfg = Config::load();
    let mut errors = cfg.errors.clone();
    errors.extend(bindings::Bindings::from_config(&cfg).1);
    let name = cfg
        .path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(defaults)".into());
    if errors.is_empty() {
        println!("{name}: OK");
        ExitCode::SUCCESS
    } else {
        for e in &errors {
            eprintln!("{e}");
        }
        ExitCode::FAILURE
    }
}
