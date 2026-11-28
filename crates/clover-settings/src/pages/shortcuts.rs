//! Atalhos de teclado: ver, mudar, criar, tirar e voltar aos padrões.
//!
//! Cada mudança vai para o `settings.lua` em `keys.<conjunto>.<combinação>`: a ação
//! (`"exec firefox"`) ou `false` (tira um atalho padrão). O que o `config.lua` define
//! continua valendo por cima (decisão D15) e aparece como "Set in config.lua".
//!
//! A combinação é escrita (`Mod+Shift+Return`), não capturada apertando as teclas: com
//! as Configurações em foco, Super+tecla aciona o atalho no clover antes de chegar aqui.

use clover_config::{KeySet, check_binding};
use clover_ui::{Key, Ui};

use crate::Settings;

/// Largura das colunas da combinação e da ação (cabem com os botões na janela).
const COMBO_W: f32 = 170.0;
const ACTION_W: f32 = 250.0;

/// Um atalho sendo mudado (`original` = a combinação antiga) ou criado (`None`).
pub struct ShortcutEdit {
    set: KeySet,
    original: Option<String>,
    combo: String,
    action: String,
    error: Option<String>,
    /// Já pôs o foco no primeiro campo.
    focused: bool,
}

/// O título de cada conjunto na página.
fn set_title(set: KeySet) -> &'static str {
    match set {
        KeySet::Global => "Both modes",
        KeySet::Float => "Floating (Windows 10)",
        KeySet::Tiling => "Tiling (i3)",
        KeySet::Resize => "Resize mode (tiling)",
    }
}

/// O caminho no `settings.lua`: `keys.tiling.Mod4+Return`.
fn binding_path(set: KeySet, combo: &str) -> String {
    format!("keys.{}.{combo}", set.name())
}

impl Settings {
    pub fn page_shortcuts(&mut self, ui: &mut Ui) {
        ui.label_dim("Write combinations like Mod+Shift+Return (Mod is the Super key).");
        ui.label_dim("Actions as in i3: exec firefox, kill, focus left, workspace number 2.");
        if let Some(message) = &self.shortcut_message {
            ui.label(message);
        }
        if ui.button("Reset all to defaults").clicked {
            self.store.remove_prefix("keys");
            self.shortcut_edit = None;
            self.shortcut_message = Some("Shortcuts are back to the defaults.".into());
        }
        // A página inteira já rola: a lista vai direto nela.
        for set in KeySet::ALL {
            self.shortcut_set(ui, set);
        }
    }

    /// Um conjunto: as linhas e, no fim, "Add shortcut".
    fn shortcut_set(&mut self, ui: &mut Ui, set: KeySet) {
        ui.subheading(set_title(set));
        let bindings: Vec<(String, String)> = set
            .of(&self.store.config.keys)
            .iter()
            .map(|(combo, action)| (combo.clone(), action.clone()))
            .collect();
        for (combo, action) in bindings {
            if self.is_editing(set, Some(&combo)) {
                self.shortcut_editor(ui);
            } else {
                self.shortcut_row(ui, set, &combo, &action);
            }
        }
        if self.is_editing(set, None) {
            self.shortcut_editor(ui);
        } else if ui.button(&format!("Add shortcut ({})", set.name())).clicked {
            self.start_edit(set, None, "");
        }
    }

    fn is_editing(&self, set: KeySet, combo: Option<&str>) -> bool {
        self.shortcut_edit
            .as_ref()
            .is_some_and(|e| e.set == set && e.original.as_deref() == combo)
    }

    fn start_edit(&mut self, set: KeySet, combo: Option<&str>, action: &str) {
        self.shortcut_edit = Some(ShortcutEdit {
            set,
            original: combo.map(str::to_string),
            combo: combo.unwrap_or("").to_string(),
            action: action.to_string(),
            error: None,
            focused: false,
        });
        self.shortcut_message = None;
    }

    /// Uma linha: combinação, ação e os botões (ou o aviso do config.lua).
    fn shortcut_row(&mut self, ui: &mut Ui, set: KeySet, combo: &str, action: &str) {
        let path = binding_path(set, combo);
        let fixed = self.store.is_fixed(&path);
        ui.row(|ui| {
            let c = ui.theme().colors.clone();
            let r = ui.allocate(COMBO_W, 32.0);
            ui.draw_text_in(combo, r, r.x, 14.0, c.window_text);
            let r = ui.allocate(ACTION_W, 32.0);
            ui.draw_text_in(action, r, r.x, 14.0, c.text_dim);
            if fixed {
                ui.label_dim("Set in config.lua");
                return;
            }
            if ui.button("Change").clicked {
                self.start_edit(set, Some(combo), action);
            }
            if ui.button("Remove").clicked {
                self.store.set_bool(&path, false);
                self.shortcut_message = Some(format!("Removed {combo}."));
            }
        });
    }

    /// Os dois campos (combinação e ação) com Save e Cancel; Enter grava, Esc desiste.
    fn shortcut_editor(&mut self, ui: &mut Ui) {
        let Some(mut edit) = self.shortcut_edit.take() else {
            return;
        };
        if !edit.focused {
            ui.focus_text("shortcut-combo");
            edit.focused = true;
        }
        let mut save = ui.key_pressed(Key::Enter);
        let mut cancel = ui.key_pressed(Key::Escape);
        ui.row(|ui| {
            ui.text_input_width("shortcut-combo", &mut edit.combo, "Mod+Shift+x", COMBO_W - 10.0);
            ui.text_input_width(
                "shortcut-action",
                &mut edit.action,
                "exec firefox",
                ACTION_W - 10.0,
            );
            save |= ui.accent_button("Save").clicked;
            cancel |= ui.button("Cancel").clicked;
        });
        if let Some(error) = &edit.error {
            ui.label(error);
        }
        if cancel {
            return;
        }
        if save {
            match self.save_shortcut(&edit) {
                Ok(message) => {
                    self.shortcut_message = Some(message);
                    return;
                }
                Err(error) => edit.error = Some(error),
            }
        }
        self.shortcut_edit = Some(edit);
    }

    /// Grava o atalho editado. Mudar a combinação tira a antiga; usar uma combinação
    /// que já existia no conjunto troca a ação dela.
    fn save_shortcut(&mut self, edit: &ShortcutEdit) -> Result<String, String> {
        let main_mod = self.store.config.general.mod_key.clone();
        let combo = check_binding(&edit.combo, &edit.action, &main_mod)?;
        let path = binding_path(edit.set, &combo);
        if self.store.is_fixed(&path) {
            return Err(format!("{combo} is set in config.lua (it wins over Settings)."));
        }
        let replaced = edit.original.as_deref() != Some(combo.as_str())
            && edit.set.of(&self.store.config.keys).contains_key(&combo);
        if let Some(old) = &edit.original
            && *old != combo
        {
            self.store.set_bool(&binding_path(edit.set, old), false);
        }
        self.store.set_text(&path, edit.action.trim());
        Ok(if replaced {
            format!("Saved {combo} (it replaced the old action of that combination).")
        } else {
            format!("Saved {combo}.")
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caminho_no_settings() {
        assert_eq!(
            binding_path(KeySet::Tiling, "Mod4+Return"),
            "keys.tiling.Mod4+Return"
        );
        assert_eq!(set_title(KeySet::Resize), "Resize mode (tiling)");
    }
}
