//! O que os favoritos e os botões de programas fazem: favoritar a aba (ou todas),
//! guardar o que as caixas mudaram, os comandos dos menus deles e rodar um programa.
//! As listas em si (e os arquivos) ficam em `bookmarks.rs` e `programs.rs`; o
//! desenho, em `bars.rs`, `bookmark_dialogs.rs` e `program_dialog.rs`.

use crate::app::Explorer;
use crate::bookmark_dialogs::{BookmarkEdit, ManageBookmarks};
use crate::bookmarks::{self, Bookmark, command_index, neighbor};
use crate::places;
use crate::program_dialog::ProgramEdit;
use crate::programs::{self, Program, command_line};

impl Explorer {
    /// Bookmarks → Bookmark This Tab (Ctrl+D): a caixa com o nome e a pasta da aba.
    pub fn bookmark_this_tab(&mut self) {
        self.bookmark_edit = Some(BookmarkEdit {
            index: None,
            name: self.tab_title(self.active),
            location: places::address_text(self.location()),
            focused: false,
        });
    }

    /// Bookmarks → Bookmark All Tabs: cada aba vira um favorito (as pastas que já
    /// são favoritos ficam como estão).
    pub fn bookmark_all_tabs(&mut self) {
        let mut new = Vec::new();
        for index in 0..self.tabs.len() {
            new.push(Bookmark {
                name: self.tab_title(index),
                path: self.tabs[index].location.clone(),
            });
        }
        let added = bookmarks::add_missing(&mut self.bookmarks, new);
        self.message = Some(match added {
            0 => "All tabs are already bookmarked".to_string(),
            1 => "Added 1 bookmark".to_string(),
            n => format!("Added {n} bookmarks"),
        });
    }

    /// O OK da caixa de um favorito: cria (sem `index`) ou troca o que existe. Sem
    /// nome, vale o nome da pasta.
    pub fn save_bookmark(&mut self, index: Option<usize>, name: &str, location: &str) {
        let path = places::typed_place(location, &self.home);
        let name = match name.trim() {
            "" => self.title_of(&path),
            typed => typed.to_string(),
        };
        let bookmark = Bookmark { name, path };
        match index {
            Some(i) if i < self.bookmarks.len() => self.bookmarks[i] = bookmark,
            _ => self.bookmarks.push(bookmark),
        }
    }

    /// O OK da caixa de um botão de programa (sem comando, nada muda).
    pub fn save_program(&mut self, index: Option<usize>, name: &str, command: &str) {
        let command = command.trim().to_string();
        if command.is_empty() {
            self.message = Some("The program needs a command".into());
            return;
        }
        let name = match name.trim() {
            "" => programs::icon_name(&command),
            typed => typed.to_string(),
        };
        let program = Program { name, command };
        match index {
            Some(i) if i < self.programs.len() => self.programs[i] = program,
            _ => self.programs.push(program),
        }
    }

    /// Roda o programa `index` na pasta mostrada, com os itens escolhidos no fim.
    pub fn run_program(&mut self, index: usize) {
        let Some(program) = self.programs.get(index).cloned() else {
            return;
        };
        let selected = self.tab().selected_paths();
        let Some((name, args)) = command_line(&program.command, &selected) else {
            return;
        };
        let mut command = std::process::Command::new(&name);
        command.args(&args);
        if !self.in_virtual() {
            command.current_dir(self.location());
        }
        if let Err(e) = command.spawn() {
            self.message = Some(format!("Cannot run {name}: {e}"));
        }
    }

    /// Os comandos dos favoritos e dos programas (menus, barras, atalhos). Devolve
    /// se era um deles.
    pub fn run_favorites_command(&mut self, id: &str) -> bool {
        match id {
            "bookmarks.add" => self.bookmark_this_tab(),
            "bookmarks.add_all" => self.bookmark_all_tabs(),
            "bookmarks.manage" => self.manage_bookmarks = Some(ManageBookmarks::new(self, 0)),
            "programs.new" => {
                self.program_edit = Some(ProgramEdit {
                    index: None,
                    name: String::new(),
                    command: String::new(),
                    focused: false,
                });
            }
            _ => return self.run_bookmark_command(id) || self.run_program_command(id),
        }
        true
    }

    /// `bookmark.go.N`, `bookmark.new_tab.N`, `bookmark.edit.N`, `bookmark.delete.N`.
    fn run_bookmark_command(&mut self, id: &str) -> bool {
        let count = self.bookmarks.len();
        let valid = |prefix: &str| command_index(id, prefix).filter(|&i| i < count);
        if let Some(i) = valid("bookmark.go.") {
            self.go(self.bookmarks[i].path.clone());
        } else if let Some(i) = valid("bookmark.new_tab.") {
            self.new_tab(self.bookmarks[i].path.clone());
        } else if let Some(i) = valid("bookmark.edit.") {
            let bookmark = &self.bookmarks[i];
            self.bookmark_edit = Some(BookmarkEdit {
                index: Some(i),
                name: bookmark.name.clone(),
                location: places::address_text(&bookmark.path),
                focused: false,
            });
        } else if let Some(i) = valid("bookmark.delete.") {
            self.bookmarks.remove(i);
        } else {
            return false;
        }
        true
    }

    /// `program.run.N`, `program.edit.N`, `program.delete.N`, `program.left.N`,
    /// `program.right.N`.
    fn run_program_command(&mut self, id: &str) -> bool {
        let count = self.programs.len();
        let valid = |prefix: &str| command_index(id, prefix).filter(|&i| i < count);
        if let Some(i) = valid("program.run.") {
            self.run_program(i);
        } else if let Some(i) = valid("program.edit.") {
            let program = &self.programs[i];
            self.program_edit = Some(ProgramEdit {
                index: Some(i),
                name: program.name.clone(),
                command: program.command.clone(),
                focused: false,
            });
        } else if let Some(i) = valid("program.delete.") {
            self.programs.remove(i);
        } else if let Some(i) = valid("program.left.") {
            self.programs.swap(i, neighbor(i, count, true));
        } else if let Some(i) = valid("program.right.") {
            self.programs.swap(i, neighbor(i, count, false));
        } else {
            return false;
        }
        true
    }

    /// Grava os favoritos e os programas se mudaram desde a última gravação (como as
    /// abas: a janela pode fechar a qualquer momento).
    pub fn save_favorites_if_changed(&mut self) {
        let text = bookmarks::to_text(&self.bookmarks);
        if text != self.saved_bookmarks {
            if let Err(e) = bookmarks::save(&bookmarks::bookmarks_file(), &self.bookmarks) {
                eprintln!("clover-files: cannot save the bookmarks: {e}");
            }
            self.saved_bookmarks = text;
        }
        let text = programs::to_text(&self.programs);
        if text != self.saved_programs {
            if let Err(e) = programs::save(&programs::programs_file(), &self.programs) {
                eprintln!("clover-files: cannot save the programs: {e}");
            }
            self.saved_programs = text;
        }
    }
}
