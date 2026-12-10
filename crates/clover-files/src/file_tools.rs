//! As ferramentas do menu Actions (como no Explorer++): Split File (divide um arquivo
//! em partes), Merge Files (junta partes num arquivo) e Destroy Files (escreve por
//! cima e apaga). Cada uma abre uma caixa; o trabalho roda numa thread (`Task`) e no
//! fim a mensagem vai para a barra de status. As contas e o mexer nos arquivos ficam
//! em `split.rs` e `shred.rs`.

use std::path::{Path, PathBuf};

use clover_ui::{Key, Ui};

use crate::app::Explorer;
use crate::bookmarks::neighbor;
use crate::choices::choice_row;
use crate::drives::short_size;
use crate::ops::items_label;
use crate::places;
use crate::shred::{PASSES, destroy};
use crate::split::{UNITS, merge_files, merged_name, part_count, part_size, split_file};
use crate::style::{HOVER, SELECTED, TEXT, TEXT_COLOR};
use crate::task::Task;

const LINE_H: f32 = 24.0;

/// Actions → Split File...
pub struct SplitDialog {
    source: PathBuf,
    size: u64,
    /// O tamanho de cada parte, como digitado, e a unidade (em `split::UNITS`).
    number: String,
    unit: usize,
    /// Onde gravar as partes.
    folder: String,
}

/// Actions → Merge Files...: as partes na ordem (dá para mudar) e o nome final.
pub struct MergeDialog {
    parts: Vec<PathBuf>,
    chosen: usize,
    name: String,
}

/// Actions → Destroy Files...: a pergunta, com quantas vezes escrever por cima.
pub struct DestroyDialog {
    paths: Vec<PathBuf>,
    /// O lugar em `shred::PASSES`.
    passes: usize,
}

/// O nome de um caminho, como texto.
fn name_of(path: &Path) -> String {
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

impl Explorer {
    /// Os arquivos escolhidos (sem pastas), na ordem do nome.
    fn selected_files(&self) -> Vec<PathBuf> {
        let mut files: Vec<PathBuf> = self
            .tab()
            .selected_entries()
            .into_iter()
            .filter(|e| !e.is_dir)
            .map(|e| e.path)
            .collect();
        files.sort();
        files
    }

    /// As ferramentas mexem em arquivos: não em This PC nem na lixeira.
    fn tools_allowed(&mut self) -> bool {
        if self.in_virtual() || self.in_trash() {
            return false;
        }
        if let Some(task) = &self.task {
            self.message = Some(format!("Wait: {}", task.label));
            return false;
        }
        true
    }

    pub fn open_split_dialog(&mut self) {
        if !self.tools_allowed() {
            return;
        }
        let files = self.selected_files();
        let [source] = files.as_slice() else {
            self.message = Some("Select one file to split".into());
            return;
        };
        let size = std::fs::metadata(source).map(|m| m.len()).unwrap_or(0);
        self.split_dialog = Some(SplitDialog {
            source: source.clone(),
            size,
            number: "1".into(),
            unit: 1,
            folder: places::address_text(self.location()),
        });
    }

    pub fn open_merge_dialog(&mut self) {
        if !self.tools_allowed() {
            return;
        }
        let parts = self.selected_files();
        if parts.len() < 2 {
            self.message = Some("Select two or more files to merge".into());
            return;
        }
        let name = merged_name(&name_of(&parts[0]));
        self.merge_dialog = Some(MergeDialog {
            parts,
            chosen: 0,
            name,
        });
    }

    pub fn open_destroy_dialog(&mut self) {
        if !self.tools_allowed() {
            return;
        }
        let paths = self.tab().selected_paths();
        if paths.is_empty() {
            return;
        }
        self.destroy_dialog = Some(DestroyDialog { paths, passes: 0 });
    }

    /// Começa um trabalho das ferramentas (a mensagem aparece já na barra de status).
    pub(crate) fn start_task(&mut self, label: String, work: impl FnOnce() -> String + Send + 'static) {
        self.message = Some(label.clone());
        self.task = Some(Task::start(label, self.waker.clone(), work));
    }

    /// Um trabalho acabou: a mensagem dele e a pasta lida de novo.
    pub fn task_finished(&mut self, message: String) {
        self.task = None;
        self.reload();
        self.message = Some(message);
    }

    fn start_split(&mut self, source: PathBuf, part: u64, dest: PathBuf) {
        let name = name_of(&source);
        self.start_task(format!("Splitting {name}…"), move || {
            match split_file(&source, part, &dest) {
                Ok(parts) => format!("Split {name} into {} parts", parts.len()),
                Err(e) => format!("Cannot split {name}: {e}"),
            }
        });
    }

    fn start_merge(&mut self, parts: Vec<PathBuf>, dest: PathBuf) {
        let name = name_of(&dest);
        self.start_task(format!("Merging into {name}…"), move || {
            match merge_files(&parts, &dest) {
                Ok(bytes) => format!(
                    "Merged {} into {name} ({})",
                    items_label(parts.len()),
                    short_size(bytes)
                ),
                Err(e) => format!("Cannot merge into {name}: {e}"),
            }
        });
    }

    fn start_destroy(&mut self, paths: Vec<PathBuf>, passes: u32) {
        let label = items_label(paths.len());
        self.tab_mut().selection.clear();
        self.start_task(format!("Destroying {label}…"), move || {
            for path in &paths {
                if let Err(e) = destroy(path, passes) {
                    return format!("Cannot destroy {}: {e}", name_of(path));
                }
            }
            format!("Destroyed {label}")
        });
    }
}

pub fn split_dialog(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.split_dialog.take() else {
        return;
    };
    let mut accepted = false;
    let mut cancelled = false;
    let part = part_size(&dialog.number, dialog.unit);
    let close = ui.dialog("Split File", 480.0, 330.0, |ui| {
        ui.label(&format!(
            "File: {} ({})",
            name_of(&dialog.source),
            short_size(dialog.size)
        ));
        ui.label("Size of each part:");
        ui.text_input_width("split-size", &mut dialog.number, "1", 120.0);
        let units: Vec<&str> = UNITS.iter().map(|(name, _)| *name).collect();
        choice_row(ui, &units, &mut dialog.unit);
        let parts = match part {
            Some(bytes) => format!("Parts: {}", part_count(dialog.size, bytes)),
            None => "Type a size bigger than zero".into(),
        };
        ui.label_dim(&parts);
        ui.label("Save the parts in:");
        ui.text_input("split-folder", &mut dialog.folder, "");
        ui.row(|ui| {
            if ui.accent_button("Split").clicked || ui.key_pressed(Key::Enter) {
                accepted = part.is_some();
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if let (true, Some(bytes)) = (accepted, part) {
        let dest = places::typed_place(&dialog.folder, &explorer.home);
        explorer.start_split(dialog.source.clone(), bytes, dest);
    }
    if accepted || cancelled || close {
        ui.clear_focus();
    } else {
        explorer.split_dialog = Some(dialog);
    }
}

pub fn merge_dialog(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.merge_dialog.take() else {
        return;
    };
    let mut accepted = false;
    let mut cancelled = false;
    let close = ui.dialog("Merge Files", 480.0, 380.0, |ui| {
        ui.label("Merge in this order:");
        ui.scroll_area("merge-parts", 120.0, |ui| {
            for index in 0..dialog.parts.len() {
                if part_line(ui, &dialog.parts[index], index == dialog.chosen) {
                    dialog.chosen = index;
                }
            }
        });
        ui.row(|ui| {
            let count = dialog.parts.len();
            for (label, up) in [("Move Up", true), ("Move Down", false)] {
                if ui.button(label).clicked {
                    let target = neighbor(dialog.chosen, count, up);
                    dialog.parts.swap(dialog.chosen, target);
                    dialog.chosen = target;
                }
            }
        });
        ui.label("Name of the merged file:");
        ui.text_input("merge-name", &mut dialog.name, "");
        ui.row(|ui| {
            if ui.accent_button("Merge").clicked || ui.key_pressed(Key::Enter) {
                accepted = !dialog.name.trim().is_empty();
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if accepted {
        let dest = explorer.location().join(dialog.name.trim());
        explorer.start_merge(dialog.parts.clone(), dest);
    }
    if accepted || cancelled || close {
        ui.clear_focus();
    } else {
        explorer.merge_dialog = Some(dialog);
    }
}

pub fn destroy_dialog(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.destroy_dialog.take() else {
        return;
    };
    let mut accepted = false;
    let mut cancelled = false;
    let what = match dialog.paths.as_slice() {
        [single] => name_of(single),
        many => items_label(many.len()),
    };
    let close = ui.dialog("Destroy Files", 480.0, 240.0, |ui| {
        ui.paragraph(&format!(
            "Overwrite and delete {what}? It cannot be recovered, not even from the Trash."
        ));
        let labels: Vec<&str> = PASSES.iter().map(|(_, label)| *label).collect();
        ui.radio_group(&labels, &mut dialog.passes);
        ui.row(|ui| {
            if ui.accent_button("Destroy").clicked {
                accepted = true;
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if accepted {
        let passes = PASSES[dialog.passes.min(PASSES.len() - 1)].0;
        explorer.start_destroy(dialog.paths.clone(), passes);
    }
    if !(accepted || cancelled || close) {
        explorer.destroy_dialog = Some(dialog);
    }
}

/// Uma linha da lista de partes. Devolve se foi escolhida.
fn part_line(ui: &mut Ui, path: &Path, chosen: bool) -> bool {
    let row = ui.allocate_tight(0.0, LINE_H);
    let id = ui.next_id("merge-part");
    let resp = ui.interact(id, row);
    if chosen {
        ui.fill(row, SELECTED);
    } else if resp.hovered {
        ui.fill(row, HOVER);
    }
    ui.draw_text_in(&name_of(path), row, row.x + 6.0, TEXT, TEXT_COLOR);
    resp.clicked
}
