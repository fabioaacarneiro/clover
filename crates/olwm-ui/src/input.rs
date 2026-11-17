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

/// Uma tecla apertada, com tudo o que ela traz. Os widgets usam `Key` e `text`; o
/// terminal precisa disto (qualquer tecla, com os modificadores).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyPress {
    /// O símbolo da tecla no xkb (ex.: `0xff52` = seta para cima, `'a' as u32` = a).
    pub keysym: u32,
    /// O texto que a tecla produz no layout atual (se produz algum).
    pub text: Option<String>,
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub logo: bool,
}

/// Botões do mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Middle,
    Right,
}

/// Um botão do mouse apertado (`pressed = true`) ou solto.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ButtonEvent {
    pub button: MouseButton,
    pub pressed: bool,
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
    /// Todas as teclas apertadas neste quadro (inclusive as de `keys`).
    pub key_presses: Vec<KeyPress>,
    /// Todos os botões apertados e soltos neste quadro (inclusive o esquerdo).
    pub buttons: Vec<ButtonEvent>,
    /// Modificadores segurados agora.
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
    /// A janela tem o foco do teclado.
    pub focused: bool,
    /// O foco mudou neste quadro.
    pub focus_changed: bool,
    /// Texto que chegou da área de transferência (depois de `ui.request_paste()`).
    pub pasted: Option<String>,
    /// Arquivos que chegaram da área de transferência (depois de
    /// `ui.request_paste_files()`).
    pub pasted_files: Option<crate::file_list::FileList>,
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
        self.key_presses.clear();
        self.buttons.clear();
        self.focus_changed = false;
        self.pasted = None;
        self.pasted_files = None;
    }
}
