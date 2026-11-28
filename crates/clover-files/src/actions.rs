//! As ações sobre arquivos: abrir, abrir o terminal, renomear, nova pasta, lixeira,
//! copiar/recortar/colar. Quem chama é o `Explorer::run_command` (menus, botões e
//! atalhos).

use std::path::PathBuf;

use clover_ui::{FileList, Ui};

use crate::app::{Confirm, Explorer, Rename};
use crate::listing::unique_name;
use crate::ops::{Job, items_label};
use crate::{places, trash};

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
                self.reload();
                // Já entra renomeando, como no Windows.
                if let Some(index) = self.tab().index_of(&name) {
                    self.tab_mut().selection.set(&name);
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
                self.reload();
                self.tab_mut().selection.set(&new_name);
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
        let trash_dir = trash::trash_dir();
        for path in &paths {
            if let Err(e) = trash::move_to_trash(path, &trash_dir) {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.message = Some(format!("Cannot delete {name}: {e}"));
                break;
            }
        }
        self.reload();
    }

    /// A resposta "Delete" da pergunta.
    pub fn confirmed(&mut self) {
        let trash_dir = trash::trash_dir();
        let result = match self.confirm.take() {
            Some(Confirm::EmptyTrash) => trash::empty(&trash_dir),
            Some(Confirm::DeleteForever(names)) => names
                .iter()
                .try_for_each(|name| trash::delete_forever(&trash_dir, name)),
            None => Ok(()),
        };
        if let Err(e) = result {
            self.message = Some(format!("Cannot delete: {e}"));
        }
        self.reload();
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
        if self.in_trash() || self.in_virtual() {
            let place = places::address_text(self.location());
            self.message = Some(format!("Cannot paste into {place}"));
            return;
        }
        ui.request_paste_files();
    }

    /// Chegaram os arquivos colados: copia (ou move) para a pasta mostrada.
    pub fn pasted(&mut self, list: FileList) {
        let dest = self.location().to_path_buf();
        self.start_job(list.paths, dest, list.cut);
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
