//! Onde o olwm desenha e de onde vêm teclado e mouse.
//!
//! - `winit`: numa janela dentro do desktop atual (para ver o olwm durante o
//!   desenvolvimento);
//! - `headless`: fora da tela, na GPU (testes automáticos, regra 17);
//! - (em breve) `drm`: direto no monitor, como sessão de verdade.

pub mod headless;
pub mod winit;

use crate::state::Olwm;

/// Dados do laço de eventos: o estado do olwm e o backend que desenha.
pub struct CalloopData {
    pub state: Olwm,
    pub backend: Backend,
}

/// Onde o olwm desenha.
pub enum Backend {
    /// Ainda não escolhido.
    None,
    /// Numa janela do desktop atual (desenvolvimento).
    Winit(Box<winit::WinitBackend>),
    /// Fora da tela, na GPU (testes automáticos).
    Headless(Box<headless::HeadlessBackend>),
}
