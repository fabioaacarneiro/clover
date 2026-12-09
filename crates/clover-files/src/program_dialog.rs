//! A caixa de um botão de programa ("New Application Button" / "Edit Application
//! Button"): o nome mostrado na barra e o comando.

use clover_ui::{Key, Ui};

use crate::app::Explorer;

/// Um botão novo (`index` vazio) ou um que já existe.
pub struct ProgramEdit {
    pub index: Option<usize>,
    pub name: String,
    pub command: String,
    /// O campo do nome já recebeu o foco.
    pub focused: bool,
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut edit) = explorer.program_edit.take() else {
        return;
    };
    let title = if edit.index.is_some() {
        "Edit Application Button"
    } else {
        "New Application Button"
    };
    let mut accepted = false;
    let mut cancelled = false;
    let close = ui.dialog(title, 460.0, 250.0, |ui| {
        ui.label("Name:");
        // O foco vai para o nome só ao abrir (senão o outro campo nunca o teria).
        if !edit.focused {
            ui.focus_text("program-name");
            edit.focused = true;
        }
        ui.text_input("program-name", &mut edit.name, "Image editor");
        ui.label("Command:");
        ui.text_input("program-command", &mut edit.command, "gimp");
        ui.label_dim("The selected items are added at the end of the command.");
        ui.row(|ui| {
            if ui.accent_button("OK").clicked || ui.key_pressed(Key::Enter) {
                accepted = true;
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if accepted {
        explorer.save_program(edit.index, &edit.name, &edit.command);
    }
    if accepted || cancelled || close {
        ui.clear_focus();
    } else {
        explorer.program_edit = Some(edit);
    }
}
