//! As caixas de diálogo da área de trabalho, desenhadas dentro dela (como as do
//! gerenciador de arquivos): apagar de vez, esvaziar a lixeira, abrir com outro
//! programa e avisos de erro.

use std::path::PathBuf;

use clover_apps::DesktopEntry;
use clover_files::ops::items_label;
use clover_ui::{Key, Ui};

use crate::actions::{shell_quote, spawn_shell};
use crate::app::Desktop;

/// A caixa aberta.
pub enum Dialog {
    /// Shift+Delete: confirmar antes de apagar de vez.
    DeleteForever(Vec<PathBuf>),
    /// Empty Trash: confirmar.
    EmptyTrash,
    /// Open with...: a lista de apps para abrir o arquivo.
    OpenWith { path: PathBuf, apps: Vec<DesktopEntry> },
    /// Um aviso (erro ao copiar, renomear...).
    Message(String),
}

/// O que o usuário respondeu neste quadro.
enum Answer {
    Yes,
    No,
}

impl Dialog {
    /// Open with...: os apps dos menus, por nome.
    pub fn open_with(path: PathBuf) -> Dialog {
        let entries = clover_apps::desktop_entries(&clover_apps::data_dirs());
        let mut apps = clover_apps::menu_entries(&entries);
        apps.sort_by_key(|app| app.name.to_lowercase());
        Dialog::OpenWith { path, apps }
    }
}

/// O comando para abrir `path` com o app: o arquivo entra no lugar do `%f`/`%u`
/// (ou no fim, se o `Exec` não tiver nenhum).
pub fn open_with_command(exec: &str, path: &std::path::Path) -> String {
    // Os códigos de arquivo viram uma marca sem "%"; os outros (%i, %c, %k...) saem
    // pelo `launch_command`, como ao rodar o app pelo menu; depois a marca vira o
    // caminho (entre aspas: espaços no nome não quebram o comando).
    const MARK: &str = "\u{1}";
    let mut command = exec.to_string();
    for code in ["%f", "%F", "%u", "%U"] {
        command = command.replace(code, MARK);
    }
    let placed = command.contains(MARK);
    let command = clover_apps::launch_command(&command);
    let quoted = shell_quote(path);
    if placed {
        command.replace(MARK, &quoted)
    } else {
        format!("{command} {quoted}")
    }
}

impl Desktop {
    /// Desenha a caixa aberta (por cima de tudo) e trata a resposta.
    pub fn dialogs(&mut self, ui: &mut Ui) {
        let Some(dialog) = self.dialog.take() else {
            return;
        };
        let keep = match &dialog {
            Dialog::DeleteForever(paths) => {
                let question = format!("Permanently delete {}?", items_label(paths.len()));
                match confirm(ui, "Delete", &question, "Delete") {
                    Some(Answer::Yes) => {
                        self.delete_forever(paths);
                        false
                    }
                    Some(Answer::No) => false,
                    None => true,
                }
            }
            Dialog::EmptyTrash => {
                let question = "Permanently delete all the items in the Trash?";
                match confirm(ui, "Empty Trash", question, "Empty Trash") {
                    Some(Answer::Yes) => {
                        self.empty_trash();
                        false
                    }
                    Some(Answer::No) => false,
                    None => true,
                }
            }
            Dialog::OpenWith { path, apps } => open_with(ui, path, apps),
            Dialog::Message(text) => message(ui, text),
        };
        // Uma caixa nova (um erro ao apagar) vale mais que a que estava aberta.
        if keep && self.dialog.is_none() {
            self.dialog = Some(dialog);
        }
    }
}

/// Pergunta com o botão de fazer (`yes`) e Cancel. `None` = ainda sem resposta.
fn confirm(ui: &mut Ui, title: &str, question: &str, yes: &str) -> Option<Answer> {
    let mut answer = None;
    let close = ui.dialog(title, 440.0, 150.0, |ui| {
        ui.label(question);
        ui.space(16.0);
        ui.row(|ui| {
            if ui.accent_button(yes).clicked || ui.key_pressed(Key::Enter) {
                answer = Some(Answer::Yes);
            }
            if ui.button("Cancel").clicked {
                answer = Some(Answer::No);
            }
        });
    });
    if close && answer.is_none() {
        return Some(Answer::No);
    }
    answer
}

/// Um aviso com OK. Devolve se continua aberto.
fn message(ui: &mut Ui, text: &str) -> bool {
    let mut ok = false;
    let close = ui.dialog("Desktop", 440.0, 160.0, |ui| {
        ui.paragraph(text);
        ui.space(12.0);
        ok = ui.accent_button("OK").clicked || ui.key_pressed(Key::Enter);
    });
    !(ok || close)
}

/// A lista de apps; escolher um abre o arquivo com ele. Devolve se continua aberto.
fn open_with(ui: &mut Ui, path: &std::path::Path, apps: &[DesktopEntry]) -> bool {
    let mut chosen = None;
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let close = ui.dialog("Open with", 420.0, 440.0, |ui| {
        ui.label(&format!("How do you want to open {name}?"));
        ui.space(8.0);
        ui.scroll_area("open-with", 330.0, |ui| {
            for app in apps {
                if ui.list_item(&app.name, false).clicked {
                    chosen = Some(app.exec.clone());
                }
            }
        });
    });
    if let Some(exec) = chosen {
        spawn_shell(&open_with_command(&exec, path));
        return false;
    }
    !close
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn arquivo_no_lugar_do_codigo() {
        let path = Path::new("/home/u/Desktop/my notes.txt");
        assert_eq!(
            open_with_command("gedit %U", path),
            "gedit '/home/u/Desktop/my notes.txt'"
        );
        assert_eq!(
            open_with_command("mousepad --new %f %i", path),
            "mousepad --new '/home/u/Desktop/my notes.txt'"
        );
        assert_eq!(
            open_with_command("vim", path),
            "vim '/home/u/Desktop/my notes.txt'"
        );
    }
}
