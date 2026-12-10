//! As ações sobre arquivos: abrir, abrir o terminal, renomear, nova pasta, lixeira,
//! copiar/recortar/colar. Quem chama é o `Explorer::run_command` (menus, botões e
//! atalhos).

use std::path::{Path, PathBuf};

use clover_ui::{FileList, Ui};

use crate::app::{Confirm, Explorer, PasteKind, Rename};
use crate::folder_picker::FolderPicker;
use crate::listing::unique_name;
use crate::ops::{Job, JobResult, items_label, make_hard_link, make_symlink, remove_tree};
use crate::properties::Properties;
use crate::undo::{UndoStep, undo};
use crate::{places, trash};

/// "1 shortcut", "2 hard links".
fn link_label(count: usize, hard: bool) -> String {
    let kind = if hard { "hard link" } else { "shortcut" };
    if count == 1 {
        format!("1 {kind}")
    } else {
        format!("{count} {kind}s")
    }
}

impl Explorer {
    /// Abre o item: pasta → entra; arquivo → o app padrão do sistema (`xdg-open`).
    pub fn open(&mut self, index: usize) {
        let Some(entry) = self.tab().entries.get(index).cloned() else {
            return;
        };
        if entry.is_dir {
            self.go(entry.path);
            return;
        }
        if let Err(e) = std::process::Command::new("xdg-open").arg(&entry.path).spawn() {
            self.message = Some(format!("Cannot open {}: {e}", entry.name));
        }
    }

    /// As pastas escolhidas, cada uma numa aba nova.
    pub fn open_selected_in_new_tab(&mut self) {
        let folders: Vec<PathBuf> = self
            .tab()
            .selected_entries()
            .into_iter()
            .filter(|e| e.is_dir)
            .map(|e| e.path)
            .collect();
        for folder in folders {
            self.new_tab(folder);
        }
    }

    /// Outra janela do gerenciador, no mesmo lugar (File → New Window).
    pub fn new_window(&mut self) {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("clover-files"));
        let mut command = std::process::Command::new(exe);
        if !self.in_virtual() {
            command.arg(self.location());
        }
        if let Err(e) = command.spawn() {
            self.message = Some(format!("Cannot open a new window: {e}"));
        }
    }

    /// O terminal escolhido no config, já nesta pasta (o "Show Command Prompt" do
    /// Explorer++).
    pub fn open_terminal(&mut self) {
        let config = clover_config::Config::load();
        let terminal = clover_config::resolve_terminal(&config.general.terminal);
        let folder = if self.in_virtual() {
            self.home.clone()
        } else {
            self.location().to_path_buf()
        };
        if let Err(e) = std::process::Command::new(&terminal).current_dir(folder).spawn() {
            self.message = Some(format!("Cannot open {terminal}: {e}"));
        }
    }

    /// Copia os caminhos dos itens escolhidos como texto (um por linha).
    pub fn copy_paths(&mut self, ui: &mut Ui) {
        let paths = self.tab().selected_paths();
        if paths.is_empty() {
            return;
        }
        let lines: Vec<String> = paths.iter().map(|p| p.display().to_string()).collect();
        ui.copy(&lines.join("\n"));
        self.message = Some(format!("Copied the path of {}", items_label(paths.len())));
    }

    pub fn new_folder(&mut self) {
        if self.in_virtual() || self.in_trash() {
            return;
        }
        let folder = self.location().to_path_buf();
        let name = unique_name(&folder, "New folder");
        match std::fs::create_dir(folder.join(&name)) {
            Ok(()) => {
                self.undo.push(UndoStep::CreatedFolder(folder.join(&name)));
                self.reload();
                // Já entra renomeando, como no Windows.
                if let Some(index) = self.tab().index_of(&name) {
                    self.tab_mut().selection.set(&name);
                    self.reveal_main = true;
                    self.renaming = Some(Rename {
                        index,
                        name,
                        focused: false,
                    });
                }
            }
            Err(e) => self.message = Some(format!("Cannot create the folder: {e}")),
        }
    }

    /// F2: o nome do item principal vira um campo de digitar.
    pub fn start_rename(&mut self) {
        if self.in_virtual() || self.in_trash() {
            return;
        }
        if let Some(index) = self.tab().main_index() {
            let name = self.tab().entries[index].name.clone();
            self.renaming = Some(Rename {
                index,
                name,
                focused: false,
            });
        }
    }

    /// Enter no campo de renomear (ou clique fora): troca o nome no disco.
    pub fn finish_rename(&mut self) {
        let Some(rename) = self.renaming.take() else {
            return;
        };
        let Some(entry) = self.tab().entries.get(rename.index).cloned() else {
            return;
        };
        let new_name = rename.name.trim().to_string();
        if new_name.is_empty() || new_name == entry.name || new_name.contains('/') {
            return;
        }
        let target = self.location().join(&new_name);
        if target.exists() {
            self.message = Some(format!("{new_name} already exists"));
            return;
        }
        match std::fs::rename(&entry.path, &target) {
            Ok(()) => {
                // Renomear a pasta recém-criada não precisa de outro passo: desfazer a
                // pasta nova apaga a pasta com o nome novo.
                if let Some(UndoStep::CreatedFolder(created)) = self.undo.last_mut()
                    && *created == entry.path
                {
                    *created = target.clone();
                } else {
                    self.undo.push(UndoStep::Renamed {
                        from: entry.path.clone(),
                        to: target.clone(),
                    });
                }
                self.reload();
                self.tab_mut().selection.set(&new_name);
                self.reveal_main = true;
            }
            Err(e) => self.message = Some(format!("Cannot rename: {e}")),
        }
    }

    /// Delete: para a lixeira (dentro da lixeira, pergunta e apaga de vez).
    pub fn delete_selected(&mut self) {
        let names = self.tab().selection.names_in(&self.tab().names());
        if names.is_empty() || self.in_virtual() {
            return;
        }
        if self.in_trash() {
            self.confirm = Some(Confirm::DeleteForever(names));
            return;
        }
        let paths = self.tab().selected_paths();
        self.move_to_trash(&paths);
    }

    /// Manda os itens para a lixeira (e guarda como desfazer).
    pub fn move_to_trash(&mut self, paths: &[PathBuf]) {
        let trash_dir = trash::trash_dir();
        let mut trashed = Vec::new();
        for path in paths {
            match trash::move_to_trash(path, &trash_dir) {
                Ok(name) => trashed.push(name),
                Err(e) => {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    self.message = Some(format!("Cannot delete {name}: {e}"));
                    break;
                }
            }
        }
        if !trashed.is_empty() {
            self.undo.push(UndoStep::Trashed(trashed));
        }
        self.reload();
    }

    /// Shift+Delete: apaga de vez, sem a lixeira (pergunta antes). Na lixeira, é o
    /// mesmo que o Delete de lá.
    pub fn delete_permanently(&mut self) {
        if self.in_virtual() || self.tab().selection.is_empty() {
            return;
        }
        if self.in_trash() {
            self.delete_selected();
            return;
        }
        self.confirm = Some(Confirm::DeletePermanently(self.tab().selected_paths()));
    }

    /// A resposta "Delete" da pergunta. Apagar uma pasta grande demora: o trabalho
    /// roda numa thread (a janela não trava) e a pasta é lida de novo no fim.
    pub fn confirmed(&mut self) {
        let Some(confirm) = self.confirm.take() else {
            return;
        };
        if let Some(task) = &self.task {
            self.message = Some(format!("Wait: {}", task.label));
            return;
        }
        let trash_dir = trash::trash_dir();
        self.start_task("Deleting...".into(), move || {
            let result = match confirm {
                Confirm::EmptyTrash => trash::empty(&trash_dir),
                Confirm::DeleteForever(names) => names
                    .iter()
                    .try_for_each(|name| trash::delete_forever(&trash_dir, name)),
                Confirm::DeletePermanently(paths) => paths.iter().try_for_each(|path| remove_tree(path)),
            };
            match result {
                Ok(()) => "Deleted".into(),
                Err(e) => format!("Cannot delete: {e}"),
            }
        });
    }

    /// Lixeira: devolve os itens escolhidos ao lugar de onde vieram.
    pub fn restore_selected(&mut self) {
        let trash_dir = trash::trash_dir();
        let names = self.tab().selection.names_in(&self.tab().names());
        for name in &names {
            if let Err(e) = trash::restore(&trash_dir, name) {
                self.message = Some(format!("Cannot restore {name}: {e}"));
                break;
            }
        }
        self.reload();
    }

    /// Ctrl+C / Ctrl+X: os caminhos vão para a área de transferência (os outros
    /// gerenciadores de arquivos também colam).
    pub fn copy(&mut self, ui: &mut Ui, cut: bool) {
        let paths = self.tab().selected_paths();
        if paths.is_empty() || self.in_virtual() {
            return;
        }
        let verb = if cut { "Cut" } else { "Copied" };
        self.message = Some(format!("{verb} {}", items_label(paths.len())));
        ui.copy_files(paths, cut);
    }

    /// Colar: pede os arquivos; eles chegam num quadro seguinte (`pasted`).
    pub fn paste(&mut self, ui: &mut Ui) {
        self.paste_as(ui, PasteKind::Files);
    }

    /// Colar como cópia/movimento, atalho ou link físico.
    pub fn paste_as(&mut self, ui: &mut Ui, kind: PasteKind) {
        self.paste_kind = kind;
        self.request_paste(ui);
    }

    fn request_paste(&mut self, ui: &mut Ui) {
        if self.in_trash() || self.in_virtual() {
            let place = places::address_text(self.location());
            self.message = Some(format!("Cannot paste into {place}"));
            return;
        }
        ui.request_paste_files();
    }

    /// Chegaram os arquivos colados: copia (ou move) para a pasta mostrada, ou cria
    /// atalhos/links para eles.
    pub fn pasted(&mut self, list: FileList) {
        let dest = self.location().to_path_buf();
        match self.paste_kind {
            PasteKind::Files => self.start_job(list.paths, dest, list.cut),
            PasteKind::Shortcut => self.make_links(&list.paths, &dest, false),
            PasteKind::HardLink => self.make_links(&list.paths, &dest, true),
        }
        self.paste_kind = PasteKind::Files;
    }

    /// Cria atalhos (ou links físicos) em `dest` para cada item.
    fn make_links(&mut self, sources: &[PathBuf], dest: &Path, hard: bool) {
        let mut created = Vec::new();
        for source in sources {
            let result = if hard {
                make_hard_link(source, dest)
            } else {
                make_symlink(source, dest)
            };
            match result {
                Ok(link) => created.push(link),
                Err(e) => {
                    self.message = Some(format!("Cannot create the link: {e}"));
                    break;
                }
            }
        }
        if !created.is_empty() {
            self.message = Some(format!("Created {}", link_label(created.len(), hard)));
            self.undo.push(UndoStep::Linked(created));
        }
        self.reload();
    }

    /// Terminou um copiar/mover: o aviso, e guarda como desfazer.
    pub fn job_finished(&mut self, result: JobResult) {
        let count = result.done.len();
        self.message = Some(match &result.error {
            None => format!("Done: {}", items_label(count)),
            Some(e) => format!("Stopped: {e}"),
        });
        if count > 0 {
            let step = if result.moved {
                UndoStep::Moved(result.done)
            } else {
                UndoStep::Copied(result.done)
            };
            self.undo.push(step);
        }
        self.reload();
    }

    /// Ctrl+Z: desfaz a última ação.
    pub fn undo_last(&mut self) {
        let Some(step) = self.undo.pop() else {
            return;
        };
        self.message = Some(match undo(&step, &trash::trash_dir()) {
            Ok(done) => done,
            Err(e) => format!("Cannot undo: {e}"),
        });
        self.reload();
    }

    /// Copy To Folder / Move To Folder: a caixa com a árvore para escolher o destino.
    pub fn open_picker(&mut self, cut: bool) {
        let sources = self.tab().selected_paths();
        if sources.is_empty() || self.in_virtual() {
            return;
        }
        let start = self.location().to_path_buf();
        let roots = [self.home.clone(), self.trash_files()];
        let drives = self.drive_roots();
        self.picker = Some(FolderPicker::new(sources, cut, start, &roots, &drives));
    }

    /// As propriedades dos itens escolhidos (sem escolha, da pasta mostrada).
    pub fn open_properties(&mut self) {
        let mut paths = self.tab().selected_paths();
        if paths.is_empty() && !self.in_virtual() {
            paths.push(self.location().to_path_buf());
        }
        if paths.is_empty() {
            return;
        }
        let waker = self.waker.clone();
        self.properties = Some(Properties::new(paths, &self.owners, waker));
    }

    /// Copia ou move numa thread (a janela segue respondendo).
    pub fn start_job(&mut self, sources: Vec<PathBuf>, dest: PathBuf, cut: bool) {
        if self.job.is_some() {
            self.message = Some("Wait for the current copy to finish".into());
            return;
        }
        let waker = self.waker.clone();
        let wake = move || {
            if let Some(waker) = &waker {
                waker.wake();
            }
        };
        let job = Job::start(sources, dest, cut, wake);
        self.message = Some(job.label.clone());
        self.job = Some(job);
    }
}
