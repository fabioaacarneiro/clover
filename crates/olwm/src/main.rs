//! olwm: compositor Wayland com modo float (Windows 10) e tiling (i3).

use olwm_config::Config;

fn main() -> std::process::ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("olwm {}", env!("CARGO_PKG_VERSION"));
        return std::process::ExitCode::SUCCESS;
    }
    if args.iter().any(|a| a == "--write-default-config") {
        return write_default_config();
    }
    if args.iter().any(|a| a == "--check-config") {
        return check_config();
    }
    eprintln!("olwm: the compositor is not ready yet");
    std::process::ExitCode::FAILURE
}

/// `olwm --write-default-config`: cria o `config.lua` comentado, se ainda não existir.
fn write_default_config() -> std::process::ExitCode {
    let Some(path) = Config::default_path() else {
        eprintln!("olwm: cannot find the configuration directory (HOME is not set)");
        return std::process::ExitCode::FAILURE;
    };
    match Config::write_default(&path) {
        Ok(true) => println!("Wrote {}", path.display()),
        Ok(false) => println!("{} already exists; nothing changed", path.display()),
        Err(e) => {
            eprintln!("olwm: {}: {e}", path.display());
            return std::process::ExitCode::FAILURE;
        }
    }
    std::process::ExitCode::SUCCESS
}

/// `olwm --check-config`: carrega o arquivo e mostra os problemas (inclusive atalhos).
fn check_config() -> std::process::ExitCode {
    let cfg = Config::load();
    let mut errors = cfg.errors.clone();
    for set in [
        olwm_config::KeySet::Global,
        olwm_config::KeySet::Float,
        olwm_config::KeySet::Tiling,
        olwm_config::KeySet::Resize,
    ] {
        errors.extend(cfg.bindings(set).1);
    }
    let name = cfg
        .path
        .as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| "(defaults)".into());
    if errors.is_empty() {
        println!("{name}: OK");
        std::process::ExitCode::SUCCESS
    } else {
        for e in &errors {
            eprintln!("{e}");
        }
        std::process::ExitCode::FAILURE
    }
}
