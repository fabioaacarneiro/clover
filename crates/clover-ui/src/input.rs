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

/// Uma edição de texto vinda do teclado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextEdit {
    Insert(String),
    Backspace,
}

/// Aplica as edições em `value`, na ordem. Devolve se mudou algo.
pub fn apply_typing(value: &mut String, typing: &[TextEdit]) -> bool {
    let mut changed = false;
    for edit in typing {
        match edit {
            TextEdit::Insert(text) => {
                for c in text.chars().filter(|c| !c.is_control()) {
                    value.push(c);
                    changed = true;
                }
            }
            TextEdit::Backspace => changed |= value.pop().is_some(),
        }
    }
    changed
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
    /// Texto digitado e apagado (já com o layout do teclado), na ordem das teclas:
    /// vários BackSpace e letras no mesmo quadro saem certos.
    pub typing: Vec<TextEdit>,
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
    /// Texto da seleção do botão do meio (depois de `ui.request_primary_paste()`).
    pub primary_pasted: Option<String>,
    /// Outro app está arrastando arquivos por cima da janela (`pointer` segue a
    /// posição do arrasto).
    pub drag_over: bool,
    /// Arquivos que outro app soltou na janela, e onde (pontos da janela).
    pub dropped_files: Option<crate::dnd::Dropped>,
}

impl Input {
    /// Limpa o que só vale um quadro (cliques, texto, teclas), mantendo a posição do
    /// mouse e o botão apertado.
    pub fn end_frame(&mut self) {
        self.pressed = false;
        self.released = false;
        self.scroll = 0.0;
        self.typing.clear();
        self.keys.clear();
        self.key_presses.clear();
        self.buttons.clear();
        self.focus_changed = false;
        self.pasted = None;
        self.pasted_files = None;
        self.primary_pasted = None;
        self.dropped_files = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apagar_e_digitar_na_ordem() {
        let mut value = "Mod4+t".to_string();
        let mut typing = vec![TextEdit::Backspace; 6];
        typing.push(TextEdit::Insert("Mod+u".into()));
        assert!(apply_typing(&mut value, &typing));
        assert_eq!(value, "Mod+u");
        // Digitar e depois apagar não é o mesmo que apagar e depois digitar.
        let mut value = "ab".to_string();
        apply_typing(&mut value, &[TextEdit::Insert("c".into()), TextEdit::Backspace]);
        assert_eq!(value, "ab");
        assert!(!apply_typing(&mut String::new(), &[TextEdit::Backspace]));
    }
}
