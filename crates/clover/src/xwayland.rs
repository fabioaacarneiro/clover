//! Apps X11 (programas antigos que não falam Wayland), pelo `xwayland-satellite`
//! (decisão D12).
//!
//! O satellite é um programa à parte: ele roda o Xwayland e mostra cada janela X11
//! para o clover como uma janela Wayland comum. Assim o clover não precisa de um segundo
//! tipo de janela em todo o código (regra 18). Aqui só escolhemos um número de display
//! livre (`:1`, `:2`...), iniciamos o satellite e passamos o `DISPLAY` aos apps.

use std::path::{Path, PathBuf};

use crate::state::Clover;

/// Onde o X guarda os sockets e as travas de cada display.
const X11_SOCKET_DIR: &str = "/tmp/.X11-unix";

/// O primeiro número de display (a partir do 1) que ninguém usa. `in_use(n)` diz se o
/// display `n` já existe. Puro, para testar.
pub fn free_display_number(in_use: impl Fn(u32) -> bool) -> Option<u32> {
    (1..64).find(|n| !in_use(*n))
}

/// O display `n` já tem socket ou trava de outro servidor X.
fn display_in_use(n: u32) -> bool {
    let socket = Path::new(X11_SOCKET_DIR).join(format!("X{n}"));
    let lock = PathBuf::from(format!("/tmp/.X{n}-lock"));
    socket.exists() || lock.exists()
}

/// Procura um programa nas pastas do `PATH`.
fn find_in_path(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(name))
        .find(|p| p.is_file())
}

impl Clover {
    /// Inicia o satellite (se ligado no config e instalado). Os apps abertos depois
    /// recebem o `DISPLAY` dele.
    pub fn start_xwayland(&mut self) {
        if !self.config.general.xwayland {
            return;
        }
        let Some(program) = find_in_path("xwayland-satellite") else {
            tracing::info!("X11 apps disabled: xwayland-satellite is not installed (see DEVELOPMENT.md)");
            return;
        };
        let Some(number) = free_display_number(display_in_use) else {
            tracing::warn!("X11 apps disabled: no free X display number");
            return;
        };
        let x_display = format!(":{number}");
        let mut command = std::process::Command::new(&program);
        command
            .arg(&x_display)
            .env("WAYLAND_DISPLAY", &self.socket_name)
            .env_remove("DISPLAY");
        match command.spawn() {
            Ok(_) => {
                tracing::info!("X11 apps on DISPLAY={x_display}");
                self.x11_display = Some(x_display);
            }
            Err(e) => tracing::warn!("xwayland-satellite failed to start: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_numbers() {
        assert_eq!(free_display_number(|_| false), Some(1));
        assert_eq!(free_display_number(|n| n <= 2), Some(3));
        assert_eq!(free_display_number(|_| true), None);
    }
}
