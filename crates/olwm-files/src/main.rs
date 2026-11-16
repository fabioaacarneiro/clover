//! Gerenciador de arquivos do olwm, no estilo do Explorador do Windows 10 escuro:
//! acesso rápido à esquerda, barra com voltar/avançar/subir e o endereço, e a lista
//! em detalhes (nome, data, tipo, tamanho).
//!
//! Uso: `olwm-files [pasta]` (sem pasta: a pasta pessoal).

mod listing;
mod trash;

use std::path::{Path, PathBuf};

use olwm_draw::file_icons::FileIcon;
use olwm_ui::{App, Key, Rect, Ui};

use listing::{Entry, human_size, kind_label, read_dir, unique_name, user_dirs};

/// Altura de cada linha da lista.
const ROW_H: f32 = 28.0;

struct Files {
    home: PathBuf,
    current: PathBuf,
    /// Pastas visitadas (para voltar) e as de onde se voltou (para avançar).
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    entries: Vec<Entry>,
    selected: Option<usize>,
    show_hidden: bool,
    /// O texto da barra de endereço.
    address: String,
    /// Renomeando: (índice, nome novo, já pôs o foco no campo).
    renaming: Option<(usize, String, bool)>,
    message: Option<String>,
}

impl Files {
    fn new(start: PathBuf) -> Self {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from("/"));
        let mut files = Files {
            home,
            current: start.clone(),
            back: Vec::new(),
            forward: Vec::new(),
            entries: Vec::new(),
            selected: None,
            show_hidden: false,
            address: String::new(),
            renaming: None,
            message: None,
        };
        files.load(start);
        files
    }

    /// Mostra uma pasta (sem mexer no histórico).
    fn load(&mut self, dir: PathBuf) {
        match read_dir(&dir, self.show_hidden) {
            Ok(entries) => {
                self.entries = entries;
                self.current = dir;
                self.message = None;
            }
            Err(e) => self.message = Some(format!("Cannot open {}: {e}", dir.display())),
        }
        self.address = self.current.display().to_string();
        self.selected = None;
        self.renaming = None;
    }

    /// Vai para outra pasta (guardando a atual para o "voltar").
    fn go(&mut self, dir: PathBuf) {
        if dir == self.current {
            return;
        }
        self.back.push(self.current.clone());
        self.forward.clear();
        self.load(dir);
    }

    fn go_back(&mut self) {
        if let Some(dir) = self.back.pop() {
            self.forward.push(self.current.clone());
            self.load(dir);
        }
    }

    fn go_forward(&mut self) {
        if let Some(dir) = self.forward.pop() {
            self.back.push(self.current.clone());
            self.load(dir);
        }
    }

    fn go_up(&mut self) {
        if let Some(parent) = self.current.parent().map(Path::to_path_buf) {
            self.go(parent);
        }
    }

    fn reload(&mut self) {
        let dir = self.current.clone();
        let selected = self.selected;
        self.load(dir);
        self.selected = selected.filter(|i| *i < self.entries.len());
    }

    /// Abre o item: pasta → entra; arquivo → o app padrão do sistema (`xdg-open`).
    fn open(&mut self, index: usize) {
        let Some(entry) = self.entries.get(index).cloned() else {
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

    fn new_folder(&mut self) {
        let name = unique_name(&self.current, "New folder");
        match std::fs::create_dir(self.current.join(&name)) {
            Ok(()) => {
                self.reload();
                // Já entra renomeando, como no Windows.
                if let Some(i) = self.entries.iter().position(|e| e.name == name) {
                    self.selected = Some(i);
                    self.renaming = Some((i, name, false));
                }
            }
            Err(e) => self.message = Some(format!("Cannot create the folder: {e}")),
        }
    }

    fn delete_selected(&mut self) {
        let Some(entry) = self.selected.and_then(|i| self.entries.get(i)).cloned() else {
            return;
        };
        match trash::move_to_trash(&entry.path, &trash::trash_dir()) {
            Ok(()) => self.reload(),
            Err(e) => self.message = Some(format!("Cannot delete {}: {e}", entry.name)),
        }
    }

    fn finish_rename(&mut self) {
        let Some((index, new_name, _)) = self.renaming.take() else {
            return;
        };
        let Some(entry) = self.entries.get(index).cloned() else {
            return;
        };
        let new_name = new_name.trim().to_string();
        if new_name.is_empty() || new_name == entry.name || new_name.contains('/') {
            return;
        }
        let target = self.current.join(&new_name);
        if target.exists() {
            self.message = Some(format!("{new_name} already exists"));
            return;
        }
        match std::fs::rename(&entry.path, &target) {
            Ok(()) => {
                self.reload();
                self.selected = self.entries.iter().position(|e| e.name == new_name);
            }
            Err(e) => self.message = Some(format!("Cannot rename: {e}")),
        }
    }

    // ---------------------------------------------------------------------
    // Tela
    // ---------------------------------------------------------------------

    fn toolbar(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            if ui.button("\u{2190}").clicked {
                self.go_back();
            }
            if ui.button("\u{2192}").clicked {
                self.go_forward();
            }
            if ui.button("\u{2191}").clicked {
                self.go_up();
            }
            ui.text_input("address", &mut self.address, "Address");
            if ui.button("Go").clicked {
                let dir = PathBuf::from(self.address.trim());
                self.go(dir);
            }
        });
        ui.row(|ui| {
            if ui.button("New folder").clicked {
                self.new_folder();
            }
            if ui.button("Rename").clicked
                && let Some(i) = self.selected
            {
                self.renaming = Some((i, self.entries[i].name.clone(), false));
            }
            if ui.button("Delete").clicked {
                self.delete_selected();
            }
            let mut hidden = self.show_hidden;
            if ui.checkbox("Hidden items", &mut hidden).changed {
                self.show_hidden = hidden;
                self.reload();
            }
        });
    }

    fn quick_access(&mut self, ui: &mut Ui) {
        ui.padding(8.0);
        ui.label_dim("Quick access");
        let mut places = vec![("Home".to_string(), self.home.clone())];
        places.extend(user_dirs(&self.home));
        places.push(("Trash".to_string(), trash::trash_dir().join("files")));
        places.push(("File system".to_string(), PathBuf::from("/")));
        for (label, path) in places {
            if ui.nav_item(&label, self.current == path).clicked {
                self.go(path);
            }
        }
    }

    /// Cabeçalho das colunas e as linhas.
    fn details(&mut self, ui: &mut Ui) {
        let header = ui.allocate(0.0, 24.0);
        let dim = ui.theme().colors.text_dim;
        let cols = columns(header);
        for (label, x) in [
            ("Name", cols[0]),
            ("Date modified", cols[1]),
            ("Type", cols[2]),
            ("Size", cols[3]),
        ] {
            ui.draw_text_in(label, header, x, 13.0, dim);
        }
        let mut open = None;
        ui.scroll_area("list", 0.0, |ui| {
            for i in 0..self.entries.len() {
                if let Some(index) = self.row(ui, i) {
                    open = Some(index);
                }
            }
        });
        if let Some(i) = open {
            self.open(i);
        }
    }

    /// Uma linha da lista. Devolve o índice se for para abrir (duplo clique).
    fn row(&mut self, ui: &mut Ui, i: usize) -> Option<usize> {
        let entry = self.entries[i].clone();
        let r = ui.allocate(0.0, ROW_H);
        let id = olwm_ui::widgets::id_from(&entry.name);
        let resp = ui.interact(id, r);
        let c = ui.theme().colors.clone();
        let selected = self.selected == Some(i);
        if selected {
            ui.fill(r, c.control_pressed);
        } else if resp.hovered {
            ui.fill(r, c.control);
        }
        if resp.clicked {
            self.selected = Some(i);
        }
        let cols = columns(r);
        let icon = if entry.is_dir {
            FileIcon::Folder
        } else {
            FileIcon::File
        };
        ui.file_icon(icon, r.x + 8.0, r.y + (ROW_H - 16.0) / 2.0, 16.0);

        let renaming_this = matches!(&self.renaming, Some((index, _, _)) if *index == i);
        if renaming_this {
            self.rename_field(ui, r);
        } else {
            let name_box = Rect::new(r.x, r.y, cols[1] - r.x - 8.0, r.h);
            ui.draw_text_in(&entry.name, name_box, cols[0], 14.0, c.window_text);
        }
        if let Some(time) = entry.modified {
            let date = chrono::DateTime::<chrono::Local>::from(time)
                .format("%d/%m/%Y %H:%M")
                .to_string();
            ui.draw_text_in(&date, r, cols[1], 14.0, c.text_dim);
        }
        ui.draw_text_in(&kind_label(&entry), r, cols[2], 14.0, c.text_dim);
        if !entry.is_dir {
            ui.draw_text_in(&human_size(entry.size), r, cols[3], 14.0, c.text_dim);
        }
        resp.double_clicked.then_some(i)
    }

    /// O campo de renomear, no lugar do nome.
    fn rename_field(&mut self, ui: &mut Ui, row: Rect) {
        let Some((_, name, focused)) = self.renaming.as_mut() else {
            return;
        };
        if !*focused {
            ui.focus_text("rename");
            *focused = true;
        }
        // O campo é desenhado por cima da linha (sem ocupar espaço novo no layout).
        let saved = ui.cursor();
        ui.set_cursor(row.x + 30.0, row.y - 2.0);
        // Cabe na coluna do nome (não cobre a data).
        let width = columns(row)[1] - row.x - 40.0;
        ui.text_input_width("rename", name, "Name", width);
        ui.set_cursor(saved.0, saved.1);
    }

    fn keys(&mut self, ui: &mut Ui) {
        if self.renaming.is_some() {
            if ui.key_pressed(Key::Enter) {
                self.finish_rename();
            } else if ui.key_pressed(Key::Escape) {
                self.renaming = None;
            }
            return;
        }
        if ui.typing() {
            if ui.key_pressed(Key::Enter) {
                let dir = PathBuf::from(self.address.trim());
                self.go(dir);
            }
            return;
        }
        if ui.key_pressed(Key::Enter)
            && let Some(i) = self.selected
        {
            self.open(i);
        }
        if ui.key_pressed(Key::Delete) {
            self.delete_selected();
        }
        if ui.key_pressed(Key::F2)
            && let Some(i) = self.selected
        {
            self.renaming = Some((i, self.entries[i].name.clone(), false));
        }
        if ui.key_pressed(Key::Backspace) {
            self.go_up();
        }
    }
}

/// Onde começa cada coluna (nome, data, tipo, tamanho) numa linha.
fn columns(r: Rect) -> [f32; 4] {
    [r.x + 32.0, r.x + r.w * 0.46, r.x + r.w * 0.68, r.x + r.w * 0.86]
}

impl App for Files {
    fn title(&self) -> String {
        let name = self.current.file_name().map(|n| n.to_string_lossy().to_string());
        name.unwrap_or_else(|| self.current.display().to_string())
    }

    fn app_id(&self) -> String {
        "olwm-files".into()
    }

    fn size(&self) -> (u32, u32) {
        (980, 620)
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.keys(ui);
        let menu_bg = ui.theme().colors.menu;
        ui.sidebar(200.0, menu_bg, |ui| self.quick_access(ui));
        ui.padding(12.0);
        self.toolbar(ui);
        let status = match &self.message {
            Some(m) => m.clone(),
            None => format!("{} items", self.entries.len()),
        };
        ui.label_dim(&status);
        self.details(ui);
    }
}

fn main() {
    let start = std::env::args()
        .nth(1)
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .unwrap_or_else(|| PathBuf::from("/"));
    if let Err(e) = olwm_ui::run(Files::new(start)) {
        eprintln!("olwm-files: {e}");
        std::process::exit(1);
    }
}
