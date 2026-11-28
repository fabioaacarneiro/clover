//! Onde o clover desenha e de onde vêm teclado e mouse.
//!
//! - `winit`: numa janela dentro do desktop atual (para ver o clover durante o
//!   desenvolvimento);
//! - `headless`: fora da tela, na GPU (testes automáticos, regra 17);
//! - `drm`: direto nos monitores, como sessão de verdade (TTY ou tela de login).

pub mod drm;
pub mod headless;
pub mod winit;

use crate::state::Clover;

/// Dados do laço de eventos: o estado do clover e o backend que desenha.
pub struct CalloopData {
    pub state: Clover,
    pub backend: Backend,
}

/// Onde o clover desenha.
pub enum Backend {
    /// Ainda não escolhido.
    None,
    /// Numa janela do desktop atual (desenvolvimento).
    Winit(Box<winit::WinitBackend>),
    /// Fora da tela, na GPU (testes automáticos).
    Headless(Box<headless::HeadlessBackend>),
    /// Direto nos monitores (sessão de verdade).
    Drm(Box<drm::DrmBackend>),
}
