//! O que aconteceu no teclado e no mouse desde o último desenho.

/// Teclas de edição e navegação que os widgets entendem.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Backspace,
    Delete,
    Enter,
    Escape,
    Tab,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    /// Renomear (como no Windows).
    F2,
}

/// A entrada de um quadro. A janela preenche; os widgets leem.
#[derive(Clone, Debug, Default)]
pub struct Input {
    /// Onde está o mouse (pontos lógicos da janela); `None` = fora da janela.
    pub pointer: Option<(f32, f32)>,
    /// O botão esquerdo está apertado agora.
    pub button_down: bool,
    /// O botão foi apertado neste quadro.
    pub pressed: bool,
    /// O botão foi solto neste quadro.
    pub released: bool,
    /// Rolagem da rodinha (pontos; positivo = para baixo).
    pub scroll: f32,
    /// Texto digitado (já com o layout do teclado).
    pub text: String,
    pub keys: Vec<Key>,
}

impl Input {
    /// Limpa o que só vale um quadro (cliques, texto, teclas), mantendo a posição do
    /// mouse e o botão apertado.
    pub fn end_frame(&mut self) {
        self.pressed = false;
        self.released = false;
        self.scroll = 0.0;
        self.text.clear();
        self.keys.clear();
    }
}
