//! Ativar janela pelo protocolo `xdg-activation`: um app pede um código (token) e
//! depois pede para trazer uma janela para a frente com ele (ex.: o terminal abre um
//! link e o navegador, já aberto, quer aparecer).
//!
//! Para uma janela em segundo plano não roubar o foco enquanto o usuário digita
//! (risco de digitar a senha no app errado), só vale o código:
//! - criado pelo clover para um programa que ele abriu (`XDG_ACTIVATION_TOKEN`), ou
//! - criado por um app que tem o foco, com o número (serial) de um clique ou tecla
//!   recente dele.
//!
//! Sem permissão, nada muda de lugar: o botão da janela no painel fica laranja
//! ("pedindo atenção"), como no Windows 10.

use std::time::Duration;

use smithay::{
    delegate_xdg_activation,
    desktop::Window,
    reexports::wayland_server::{Resource, protocol::wl_surface::WlSurface},
    wayland::xdg_activation::{
        XdgActivationHandler, XdgActivationState, XdgActivationToken, XdgActivationTokenData,
    },
};

use crate::state::Clover;
use crate::window_data::with_data;

/// Quanto tempo um código vale.
const TOKEN_LIFETIME: Duration = Duration::from_secs(10);
/// Códigos vencidos ainda ficam guardados um pouco: um pedido com código vencido
/// pinta o botão de laranja (o Smithay ignora em silêncio um código que não conhece).
const TOKEN_KEPT: Duration = Duration::from_secs(60);

/// O pedido pode trazer a janela? `age`: desde a criação do código; `used`: já
/// trouxe uma janela antes; `created_by_clover`: o clover deu o código a um programa
/// que abriu; `serial_after_focus`: o app que criou o código tem o foco e informou um
/// clique ou tecla de depois que ganhou o foco.
pub fn token_valid(age: Duration, used: bool, created_by_clover: bool, serial_after_focus: bool) -> bool {
    if used || age >= TOKEN_LIFETIME {
        return false;
    }
    created_by_clover || serial_after_focus
}

impl XdgActivationHandler for Clover {
    fn activation_state(&mut self) -> &mut XdgActivationState {
        &mut self.xdg_activation_state
    }

    fn request_activation(
        &mut self,
        token: XdgActivationToken,
        data: XdgActivationTokenData,
        surface: WlSurface,
    ) {
        self.forget_old_tokens();
        let used = !self.used_activation_tokens.insert(token.to_string());
        // `create_external_token` (o do clover) não tem cliente.
        let created_by_clover = data.client_id.is_none();
        let allowed = token_valid(
            data.timestamp.elapsed(),
            used,
            created_by_clover,
            self.serial_after_focus(&data),
        );
        let Some(window) = self.any_window_for_surface(&surface) else {
            return;
        };
        tracing::info!(
            "activation request for '{}': allowed = {allowed}",
            crate::window_data::title_of(&window)
        );
        self.answer_activation(&window, allowed);
    }
}

delegate_xdg_activation!(Clover);

impl Clover {
    /// O app que criou o código tem o foco do teclado e o serial informado é de
    /// depois que ele ganhou o foco (como fazem o anvil e o niri).
    fn serial_after_focus(&self, data: &XdgActivationTokenData) -> bool {
        let Some((serial, _)) = data.serial else {
            return false;
        };
        let Some(keyboard) = self.seat.get_keyboard() else {
            return false;
        };
        let focused_client = keyboard
            .current_focus()
            .and_then(|surface| surface.client())
            .map(|client| client.id());
        let has_focus = focused_client.is_some() && focused_client == data.client_id;
        let after_enter = keyboard
            .last_enter()
            .is_some_and(|enter| serial.is_no_older_than(&enter));
        has_focus && after_enter
    }

    /// Joga fora os códigos velhos (e a marca de "usado" deles).
    fn forget_old_tokens(&mut self) {
        self.xdg_activation_state
            .retain_tokens(|_, data| data.timestamp.elapsed() < TOKEN_KEPT);
        let state = &self.xdg_activation_state;
        self.used_activation_tokens
            .retain(|token| state.tokens().any(|(known, _)| known.as_str() == token));
    }

    /// Um código novo para um programa que o clover abre.
    pub fn new_activation_token(&mut self) -> String {
        self.forget_old_tokens();
        let (token, _) = self.xdg_activation_state.create_external_token(None);
        token.to_string()
    }

    /// A janela desta superfície, também se estiver minimizada ou em outra área de
    /// trabalho (fora do `Space`).
    fn any_window_for_surface(&self, surface: &WlSurface) -> Option<Window> {
        self.windows
            .iter()
            .find(|w| w.toplevel().is_some_and(|t| t.wl_surface() == surface))
            .cloned()
    }

    /// Pedido com permissão → traz a janela; sem → o botão do painel pede atenção.
    pub fn answer_activation(&mut self, window: &Window, allowed: bool) {
        if allowed {
            self.activate_window(window);
        } else if self.focused_window().as_ref() != Some(window) {
            with_data(window, |d| d.attention = true);
            self.dirty = true;
        }
    }

    /// Traz a janela como o botão do painel: troca para a área de trabalho dela,
    /// restaura se estiver minimizada, põe na frente e dá o foco (float e tiling).
    pub fn activate_window(&mut self, window: &Window) {
        let workspace = with_data(window, |d| d.workspace);
        self.switch_workspace(workspace);
        if self.minimized.contains(window) {
            self.unminimize(window);
        } else {
            self.focus_window(Some(window));
        }
        self.dirty = true;
    }

    /// A janela ganhou o foco: não pede mais atenção.
    pub fn clear_attention(&mut self, surface: Option<&WlSurface>) {
        let Some(window) = surface.and_then(|s| self.any_window_for_surface(s)) else {
            return;
        };
        with_data(&window, |d| d.attention = false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEW: Duration = Duration::from_secs(1);

    #[test]
    fn codigo_do_clover_ou_com_serial_vale() {
        assert!(token_valid(NEW, false, true, false));
        assert!(token_valid(NEW, false, false, true));
    }

    #[test]
    fn sem_serial_nem_clover_nao_vale() {
        assert!(!token_valid(NEW, false, false, false));
    }

    #[test]
    fn vencido_ou_usado_nao_vale() {
        assert!(!token_valid(Duration::from_secs(10), false, true, true));
        assert!(!token_valid(NEW, true, true, true));
    }
}
