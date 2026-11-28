//! Passa o ambiente da sessão (o `WAYLAND_DISPLAY` do clover e companhia) ao D-Bus e ao
//! systemd do usuário.
//!
//! Por quê: muitos apps não são filhos do clover. O `gnome-terminal`, o Nautilus e outros
//! apps GNOME só pedem ao D-Bus que inicie o servidor deles, e quem inicia é o systemd
//! do usuário, com o ambiente *dele*. Sem isto, esse servidor não sabe onde está a tela
//! do clover e fecha ("Não foi possível abrir a tela"), e o app nunca aparece.
//!
//! Só na sessão de verdade (DRM): no `--winit` e nos testes isso trocaria a tela dos
//! apps do desktop de verdade do usuário pela do clover.

use std::process::Command;

/// As variáveis publicadas, no formato `NOME=valor`.
pub fn activation_vars(wayland_display: &str, x11_display: Option<&str>) -> Vec<String> {
    let mut vars = vec![
        format!("WAYLAND_DISPLAY={wayland_display}"),
        "XDG_CURRENT_DESKTOP=clover".to_string(),
        "XDG_SESSION_DESKTOP=clover".to_string(),
        "XDG_SESSION_TYPE=wayland".to_string(),
    ];
    // Apps X11 só com o xwayland-satellite; sem ele, nenhum DISPLAY (o de uma sessão
    // anterior apontaria para uma tela que não existe mais).
    if let Some(display) = x11_display {
        vars.push(format!("DISPLAY={display}"));
    }
    vars
}

/// Roda o `dbus-update-activation-environment --systemd` com as variáveis da sessão.
pub fn publish(wayland_display: &str, x11_display: Option<&str>) {
    let vars = activation_vars(wayland_display, x11_display);
    let result = Command::new("dbus-update-activation-environment")
        .arg("--systemd")
        .args(&vars)
        .status();
    match result {
        Ok(status) if status.success() => tracing::info!("session environment published: {}", vars.join(" ")),
        Ok(status) => tracing::warn!("dbus-update-activation-environment exited with {status}"),
        Err(e) => tracing::warn!("dbus-update-activation-environment not available: {e}"),
    }
    // Sem DISPLAY nesta sessão: tira o de uma sessão anterior do systemd do usuário.
    if x11_display.is_none() {
        let _ = Command::new("systemctl")
            .args(["--user", "unset-environment", "DISPLAY"])
            .status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sem_x11_nao_publica_display() {
        let vars = activation_vars("wayland-1", None);
        assert!(vars.contains(&"WAYLAND_DISPLAY=wayland-1".to_string()));
        assert!(vars.contains(&"XDG_CURRENT_DESKTOP=clover".to_string()));
        assert!(!vars.iter().any(|v| v.starts_with("DISPLAY=")));
    }

    #[test]
    fn com_x11_publica_display() {
        let vars = activation_vars("wayland-1", Some(":3"));
        assert!(vars.contains(&"DISPLAY=:3".to_string()));
    }
}
