//! O teclado na área de trabalho (só chega depois de um clique nela: a camada pede o
//! teclado "sob demanda"). Os atalhos do Explorador do Windows: Enter abre, F2
//! renomeia, Delete manda para a lixeira (Shift+Delete apaga de vez), F5 relê e
//! Ctrl+A/C/X/V/Z.

use clover_ui::{Key, Rect, Ui};

use crate::app::Desktop;
use crate::dialogs::Dialog;
use crate::selection::grid_order;

/// Os símbolos xkb do F5 e do Delete (o F5 não tem um `Key` no `clover-ui`).
const KEYSYM_F5: u32 = 0xffc2;
const KEYSYM_DELETE: u32 = 0xffff;

impl Desktop {
    pub fn keyboard(&mut self, ui: &mut Ui, places: &[(String, Rect)]) {
        // Com um menu ou uma caixa aberta, o teclado é deles.
        if self.menu.is_open() || self.dialog.is_some() {
            return;
        }
        if self.rename.is_some() {
            self.rename_keys(ui);
            return;
        }
        if ui.key_pressed(Key::Enter) {
            self.open_selected();
        }
        if ui.key_pressed(Key::Delete) {
            // O Shift de cada tecla vem com ela: no fim do quadro ele já pode ter
            // sido solto.
            let shift = ui
                .input()
                .key_presses
                .iter()
                .any(|k| k.keysym == KEYSYM_DELETE && k.shift);
            let paths = self.selected_paths();
            if paths.is_empty() {
                // Nada a apagar (só o Trash escolhido, ou nada).
            } else if shift {
                self.dialog = Some(Dialog::DeleteForever(paths));
            } else {
                self.move_to_trash(&paths);
            }
        }
        if ui.key_pressed(Key::F2) {
            self.start_rename();
        }
        let f5 = ui.input().key_presses.iter().any(|k| k.keysym == KEYSYM_F5);
        if f5 {
            self.reload();
        }
        self.ctrl_keys(ui, places);
    }

    fn ctrl_keys(&mut self, ui: &mut Ui, places: &[(String, Rect)]) {
        if ui.ctrl_pressed('a') {
            self.selection.select_all(&grid_order(places));
        }
        if ui.ctrl_pressed('c') {
            self.copy_selected(ui, false);
        }
        if ui.ctrl_pressed('x') {
            self.copy_selected(ui, true);
        }
        if ui.ctrl_pressed('v') {
            ui.request_paste_files();
        }
        if ui.ctrl_pressed('z') {
            self.undo_last();
        }
    }

    /// Renomeando: as letras vão para o nome; Enter confirma, Esc desiste.
    fn rename_keys(&mut self, ui: &mut Ui) {
        let typing = ui.input().typing.clone();
        if let Some(rename) = &mut self.rename {
            rename.type_text(&typing);
        }
        let keys = &ui.input().keys;
        if keys.contains(&Key::Enter) {
            self.finish_rename();
        } else if keys.contains(&Key::Escape) {
            self.rename = None;
        }
    }
}
