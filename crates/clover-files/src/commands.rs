//! Os comandos do gerenciador de arquivos. Menus, barra de botões e atalhos do
//! teclado falam a mesma língua: um texto como `"go.back"` ou `"edit.paste"`, que o
//! `Explorer::run_command` executa (um lugar só para cada ação).
//!
//! As partes da tela que precisam de um dado junto (qual item abrir, qual aba)
//! mandam uma `Action`.

use std::path::PathBuf;

use clover_ui::KeyPress;

/// O que uma parte da tela pediu neste quadro (executado depois de desenhar tudo,
/// para nada mudar no meio do desenho).
#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    /// Um comando pelo nome (`"go.up"`), como os dos menus.
    Command(String),
    /// Ir para um lugar (árvore, barra de endereço).
    GoTo(PathBuf),
    /// Abrir o item `index` da lista (pasta: entra; arquivo: o app padrão).
    Open(usize),
    SwitchTab(usize),
    CloseTab(usize),
    /// Itens soltos numa pasta (arrastando): mover, ou copiar com Ctrl.
    Drop {
        paths: Vec<PathBuf>,
        target: PathBuf,
        copy: bool,
    },
    /// Levar uma aba para outro lugar na barra (arrastando).
    MoveTab {
        from: usize,
        to: usize,
    },
    /// Menu de contexto de uma aba.
    TabMenu {
        index: usize,
        x: f32,
        y: f32,
    },
    /// Abrir ou fechar uma pasta da árvore.
    ToggleFolder(PathBuf),
    /// Menu de contexto na lista, onde está o mouse (pontos da janela): num item
    /// (`on_item`) ou no espaço vazio.
    ListMenu {
        x: f32,
        y: f32,
        on_item: bool,
    },
    /// Menu de contexto no título das colunas (mostrar/esconder colunas).
    HeaderMenu {
        x: f32,
        y: f32,
    },
    /// Menu de contexto de um favorito da barra (`index`) ou da barra vazia.
    BookmarkMenu {
        index: Option<usize>,
        x: f32,
        y: f32,
    },
    /// Menu de contexto de um botão de programa (`index`) ou da barra vazia.
    ProgramMenu {
        index: Option<usize>,
        x: f32,
        y: f32,
    },
    /// Ir para a pasta de um item e deixá-lo escolhido (resultado da busca).
    Reveal(PathBuf),
    /// Menu de contexto numa pasta da árvore.
    TreeMenu {
        path: PathBuf,
        x: f32,
        y: f32,
    },
}

// Símbolos das teclas no xkb (os que os atalhos usam).
const KEY_BACKSPACE: u32 = 0xff08;
const KEY_TAB: u32 = 0xff09;
const KEY_SHIFT_TAB: u32 = 0xfe20;
const KEY_RETURN: u32 = 0xff0d;
const KEY_ESCAPE: u32 = 0xff1b;
const KEY_HOME: u32 = 0xff50;
const KEY_LEFT: u32 = 0xff51;
const KEY_UP: u32 = 0xff52;
const KEY_RIGHT: u32 = 0xff53;
const KEY_F2: u32 = 0xffbf;
const KEY_F4: u32 = 0xffc1;
const KEY_F5: u32 = 0xffc2;
const KEY_DELETE: u32 = 0xffff;

/// O comando de um atalho do teclado (os do Explorer++, mais os comuns no Linux:
/// `Ctrl+H` mostra os ocultos). `None` se a tecla não é atalho.
pub fn shortcut_command(key: &KeyPress) -> Option<String> {
    let letter = char::from_u32(key.keysym).map(|c| c.to_ascii_lowercase());
    let plain = !key.ctrl && !key.alt;
    let ctrl_only = key.ctrl && !key.alt && !key.shift;
    let command = match (key.keysym, letter) {
        // Abas.
        (_, Some('t')) if ctrl_only => "file.new_tab",
        (_, Some('w')) if ctrl_only => "file.close_tab",
        (_, Some('n')) if ctrl_only => "file.new_window",
        (KEY_TAB, _) if key.ctrl && !key.shift => "tab.next",
        (KEY_TAB | KEY_SHIFT_TAB, _) if key.ctrl && key.shift => "tab.previous",
        (_, Some(digit @ '1'..='9')) if ctrl_only => return Some(format!("tab.select.{digit}")),
        // Navegar.
        (KEY_LEFT, _) if key.alt => "go.back",
        (KEY_RIGHT, _) if key.alt => "go.forward",
        (KEY_UP, _) if key.alt => "go.up",
        (KEY_HOME, _) if key.alt => "go.home",
        (KEY_BACKSPACE, _) if plain => "go.up",
        (_, Some('l')) if ctrl_only => "go.address",
        (_, Some('d')) if key.alt && !key.ctrl => "go.address",
        (KEY_F4, _) if plain => "go.address",
        (KEY_F5, _) if plain => "view.refresh",
        (_, Some('r')) if ctrl_only => "view.refresh",
        (_, Some('h')) if ctrl_only => "view.show_hidden",
        // Arquivos.
        (KEY_RETURN, _) if plain => "file.open",
        (KEY_F2, _) if plain => "file.rename",
        (KEY_DELETE, _) if plain && !key.shift => "file.delete",
        (KEY_DELETE, _) if plain && key.shift => "file.delete_permanently",
        (KEY_RETURN, _) if key.alt && !key.ctrl => "file.properties",
        (_, Some('z')) if ctrl_only => "edit.undo",
        (_, Some('n')) if key.ctrl && key.shift && !key.alt => "actions.new_folder",
        (_, Some('c')) if ctrl_only => "edit.copy",
        (_, Some('x')) if ctrl_only => "edit.cut",
        (_, Some('v')) if ctrl_only => "edit.paste",
        (_, Some('a')) if ctrl_only => "selection.all",
        // Favoritos.
        (_, Some('d')) if ctrl_only => "bookmarks.add",
        (_, Some('b')) if key.ctrl && key.shift && !key.alt => "bookmarks.manage",
        (_, Some('a')) if key.ctrl && key.shift && !key.alt => "selection.wildcard",
        (_, Some('i')) if ctrl_only => "selection.invert",
        // Ferramentas.
        (_, Some('f')) if ctrl_only => "tools.search",
        (KEY_ESCAPE, _) if plain => "selection.none",
        _ => return None,
    };
    Some(command.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(keysym: u32, ctrl: bool, shift: bool, alt: bool) -> KeyPress {
        KeyPress {
            keysym,
            ctrl,
            shift,
            alt,
            ..KeyPress::default()
        }
    }

    fn command(keysym: u32, ctrl: bool, shift: bool, alt: bool) -> Option<String> {
        shortcut_command(&key(keysym, ctrl, shift, alt))
    }

    #[test]
    fn atalhos() {
        assert_eq!(
            command('t' as u32, true, false, false).as_deref(),
            Some("file.new_tab")
        );
        assert_eq!(
            command('3' as u32, true, false, false).as_deref(),
            Some("tab.select.3")
        );
        assert_eq!(command(KEY_LEFT, false, false, true).as_deref(), Some("go.back"));
        assert_eq!(
            command(KEY_BACKSPACE, false, false, false).as_deref(),
            Some("go.up")
        );
        assert_eq!(
            command(KEY_F5, false, false, false).as_deref(),
            Some("view.refresh")
        );
        assert_eq!(
            command(KEY_DELETE, false, false, false).as_deref(),
            Some("file.delete")
        );
        // Com Shift, a letra pode chegar maiúscula: vale do mesmo jeito.
        assert_eq!(
            command('N' as u32, true, true, false).as_deref(),
            Some("actions.new_folder")
        );
        assert_eq!(
            command('n' as u32, true, false, false).as_deref(),
            Some("file.new_window")
        );
        assert_eq!(
            command(KEY_TAB, true, true, false).as_deref(),
            Some("tab.previous")
        );
        assert_eq!(
            command(KEY_SHIFT_TAB, true, true, false).as_deref(),
            Some("tab.previous")
        );
        assert_eq!(
            command('d' as u32, true, false, false).as_deref(),
            Some("bookmarks.add")
        );
        assert_eq!(
            command('B' as u32, true, true, false).as_deref(),
            Some("bookmarks.manage")
        );
        assert_eq!(
            command('f' as u32, true, false, false).as_deref(),
            Some("tools.search")
        );
        // Letras sem Ctrl não são atalho (são digitação).
        assert_eq!(command('c' as u32, false, false, false), None);
        // Seta sem Alt não volta.
        assert_eq!(command(KEY_LEFT, false, false, false), None);
    }
}
