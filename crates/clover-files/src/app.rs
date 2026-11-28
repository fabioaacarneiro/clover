//! O estado do gerenciador de arquivos (`Explorer`) e o que ele faz quando um comando
//! chega: navegar, abas, mostrar/esconder partes. As ações sobre arquivos (abrir,
//! renomear, copiar, apagar) ficam em `actions.rs`; o desenho, nos arquivos de cada
//! parte da tela (`toolbar.rs`, `folders_pane.rs`, `file_view.rs`...).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use clover_ui::{App, MenuState, Ui, Waker};

use crate::arrange::{GroupBy, sort_entries};
use crate::columns::{Column, ColumnSetting, default_columns};
use crate::commands::{Action, shortcut_command};
use crate::drives::DriveScan;
use crate::icons::Icons;
use crate::listing::{Entry, folder_entry, read_dir, user_dirs};
use crate::ops::{Job, items_label};
use crate::tab::{Tab, active_after_close};
use crate::thumbs::Thumbnails;
use crate::tree::{FolderTree, Root};
use crate::users::read_user_names;
use crate::view_mode::ViewMode;
use crate::{menu_items, places, trash};

/// Quais partes da janela aparecem (menu View) e o tamanho das que se arrastam.
pub struct Layout {
    pub toolbar: bool,
    pub address_bar: bool,
    pub folders: bool,
    pub display_window: bool,
    pub status_bar: bool,
    pub folders_width: f32,
    pub display_height: f32,
}

/// Renomeando um item no lugar (F2): qual, o nome sendo digitado e se o campo já
/// recebeu o foco.
pub struct Rename {
    pub index: usize,
    pub name: String,
    pub focused: bool,
}

/// Uma pergunta antes de apagar de vez.
#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    EmptyTrash,
    DeleteForever(Vec<String>),
}

pub struct Explorer {
    pub home: PathBuf,
    pub tabs: Vec<Tab>,
    pub active: usize,
    pub show_hidden: bool,
    pub layout: Layout,
    /// O texto da barra de endereço (o caminho, ou o que está sendo digitado).
    pub address: String,
    pub tree: FolderTree,
    pub menu: MenuState,
    pub renaming: Option<Rename>,
    pub confirm: Option<Confirm>,
    pub about_open: bool,
    /// As colunas da lista em detalhes (na ordem; valem para todas as abas).
    pub columns: Vec<ColumnSetting>,
    /// A caixa "Select Columns" aberta, com a linha escolhida (para subir/descer).
    pub columns_dialog: Option<usize>,
    /// Número → nome dos usuários (coluna Owner).
    pub owners: HashMap<u32, String>,
    /// Aviso na barra de status (erro, "Copied 2 items"...).
    pub message: Option<String>,
    /// Copiar ou mover em andamento.
    pub job: Option<Job>,
    pub icons: Icons,
    pub thumbs: Thumbnails,
    pub drives: DriveScan,
    /// A lixeira tem algo (o ícone dela fica cheio).
    pub trash_full: bool,
    /// O que as partes da tela pediram neste quadro.
    pub actions: Vec<Action>,
    pub waker: Option<Waker>,
}

impl Explorer {
    pub fn new(start: Option<PathBuf>) -> Explorer {
        let home = home_dir();
        let config = clover_config::Config::load();
        let start = start.unwrap_or_else(|| places::start_place(&config.files.start, &home));
        let mut explorer = Explorer {
            home,
            tabs: vec![Tab::new(start.clone())],
            active: 0,
            show_hidden: config.files.show_hidden,
            layout: Layout {
                toolbar: true,
                address_bar: true,
                folders: true,
                display_window: true,
                status_bar: true,
                folders_width: 220.0,
                display_height: 76.0,
            },
            address: String::new(),
            tree: FolderTree::default(),
            menu: MenuState::default(),
            renaming: None,
            confirm: None,
            about_open: false,
            columns: default_columns(),
            columns_dialog: None,
            owners: read_user_names(),
            message: None,
            job: None,
            icons: Icons::new(config.theme.icon_theme),
            thumbs: Thumbnails::new(),
            drives: DriveScan::new(),
            trash_full: false,
            actions: Vec::new(),
            waker: None,
        };
        explorer.load(start);
        explorer
    }

    // ---------------------------------------------------------------------
    // A aba aberta
    // ---------------------------------------------------------------------

    pub fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }

    pub fn tab_mut(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }

    pub fn location(&self) -> &Path {
        &self.tab().location
    }

    /// A pasta da lixeira (onde os itens apagados ficam).
    pub fn trash_files(&self) -> PathBuf {
        trash::trash_dir().join("files")
    }

    pub fn in_trash(&self) -> bool {
        self.location() == self.trash_files()
    }

    /// Mostrando This PC (não dá para criar, colar nem apagar).
    pub fn in_virtual(&self) -> bool {
        places::is_virtual(self.location())
    }

    /// O nome de um lugar (título das abas, da janela e da árvore).
    pub fn title_of(&self, path: &Path) -> String {
        places::title_of(path, &self.home, &self.trash_files())
    }

    // ---------------------------------------------------------------------
    // Navegar
    // ---------------------------------------------------------------------

    /// Lê o lugar na aba aberta (sem mexer no histórico).
    pub fn load(&mut self, place: PathBuf) {
        match self.read_place(&place) {
            Ok(mut entries) => {
                let (sort, ascending) = (self.tab().sort, self.tab().ascending);
                sort_entries(&mut entries, sort, ascending, &self.owners);
                let tab = self.tab_mut();
                tab.entries = entries;
                tab.location = place;
                self.message = None;
            }
            Err(e) => self.message = Some(format!("Cannot open {}: {e}", places::address_text(&place))),
        }
        self.tab_mut().selection.clear();
        self.address = places::address_text(self.location());
        self.renaming = None;
        self.confirm = None;
        self.trash_full = std::fs::read_dir(self.trash_files()).is_ok_and(|mut items| items.next().is_some());
        let location = self.location().to_path_buf();
        let drives = self.drive_roots();
        let roots = [self.home.clone(), self.trash_files()];
        self.tree.reveal(&location, &roots, &drives);
    }

    /// Os itens de um lugar: This PC mostra os discos; uma pasta, o que tem dentro.
    fn read_place(&self, place: &Path) -> std::io::Result<Vec<Entry>> {
        if !places::is_virtual(place) {
            return read_dir(place, self.show_hidden);
        }
        let mut entries = Vec::new();
        for drive in self.drive_roots() {
            entries.extend(folder_entry(&drive.path, &drive.label));
        }
        Ok(entries)
    }

    /// Os discos como raízes da árvore (os filhos de This PC). Antes da primeira
    /// leitura dos discos, só o do sistema.
    pub fn drive_roots(&self) -> Vec<Root> {
        if self.drives.list.is_empty() {
            return vec![Root {
                label: places::ROOT_NAME.into(),
                path: PathBuf::from("/"),
            }];
        }
        let mut roots = Vec::new();
        for drive in &self.drives.list {
            roots.push(Root {
                label: drive.name.clone(),
                path: drive.path.clone(),
            });
        }
        roots
    }

    /// As raízes da árvore de pastas.
    pub fn tree_roots(&self) -> Vec<Root> {
        vec![
            Root {
                label: "Home".into(),
                path: self.home.clone(),
            },
            Root {
                label: "This PC".into(),
                path: places::this_pc(),
            },
            Root {
                label: "Trash".into(),
                path: self.trash_files(),
            },
        ]
    }

    /// Vai para outro lugar (guardando o atual para o "voltar").
    pub fn go(&mut self, place: PathBuf) {
        if place == self.location() {
            return;
        }
        let current = self.location().to_path_buf();
        let tab = self.tab_mut();
        tab.back.push(current);
        tab.forward.clear();
        self.load(place);
    }

    fn go_back(&mut self) {
        let Some(place) = self.tab_mut().back.pop() else {
            return;
        };
        let current = self.location().to_path_buf();
        self.tab_mut().forward.push(current);
        self.load(place);
    }

    fn go_forward(&mut self) {
        let Some(place) = self.tab_mut().forward.pop() else {
            return;
        };
        let current = self.location().to_path_buf();
        self.tab_mut().back.push(current);
        self.load(place);
    }

    fn go_up(&mut self) {
        if let Some(parent) = places::parent(self.location()) {
            self.go(parent);
        }
    }

    /// Uma pasta do usuário (Documents...; o lugar vem do `user-dirs.dirs`) se
    /// existir; senão a pasta pessoal.
    fn go_user_dir(&mut self, name: &str) {
        let mut place = self.home.clone();
        for (label, path) in user_dirs(&self.home) {
            if label == name {
                place = path;
            }
        }
        self.go(place);
    }

    /// Lê o lugar de novo (F5), mantendo os escolhidos e o aviso.
    pub fn reload(&mut self) {
        let selection = self.tab().selection.clone();
        let message = self.message.clone();
        let place = self.location().to_path_buf();
        self.tree.forget();
        self.load(place);
        let names = self.tab().names();
        let tab = self.tab_mut();
        tab.selection = selection;
        tab.selection.keep_only(&names);
        if self.message.is_none() {
            self.message = message;
        }
    }

    // ---------------------------------------------------------------------
    // Abas
    // ---------------------------------------------------------------------

    /// Uma aba nova em `place`, com o mesmo modo de visão, ordem e grupos da aberta.
    pub fn new_tab(&mut self, place: PathBuf) {
        let current = self.tab();
        let mut tab = Tab::new(place.clone());
        tab.view = current.view;
        tab.sort = current.sort;
        tab.ascending = current.ascending;
        tab.group_by = current.group_by;
        self.tabs.push(tab);
        self.active = self.tabs.len() - 1;
        self.load(place);
    }

    pub fn switch_tab(&mut self, index: usize) {
        if index >= self.tabs.len() || index == self.active {
            return;
        }
        self.active = index;
        // Relê o lugar (pode ter mudado enquanto a aba estava escondida).
        self.reload();
    }

    /// Fecha uma aba. A última não fecha (a janela fica com uma).
    pub fn close_tab(&mut self, index: usize) {
        if self.tabs.len() < 2 || index >= self.tabs.len() {
            return;
        }
        let next = active_after_close(self.active, index, self.tabs.len());
        self.tabs.remove(index);
        self.active = next;
        self.reload();
    }

    // ---------------------------------------------------------------------
    // Comandos
    // ---------------------------------------------------------------------

    /// Executa o que as partes da tela pediram neste quadro.
    fn run_actions(&mut self, ui: &mut Ui) {
        let actions = std::mem::take(&mut self.actions);
        for action in actions {
            match action {
                Action::Command(id) => self.run_command(&id, ui),
                Action::GoTo(place) => self.go(place),
                Action::Open(index) => self.open(index),
                Action::SwitchTab(index) => self.switch_tab(index),
                Action::CloseTab(index) => self.close_tab(index),
                Action::ToggleFolder(path) => self.tree.toggle(&path),
                Action::ListMenu { x, y, on_item } => {
                    let items = menu_items::list_menu(self, on_item);
                    self.menu.open_at(x, y, items);
                }
                Action::HeaderMenu { x, y } => {
                    let items = menu_items::header_menu(self);
                    self.menu.open_at(x, y, items);
                }
                Action::TreeMenu { path, x, y } => {
                    let items = menu_items::tree_menu(&path);
                    self.menu.open_at(x, y, items);
                }
            }
            ui.request_repaint();
        }
    }

    /// Um comando pelo nome (menus, barra de botões, atalhos).
    pub fn run_command(&mut self, id: &str, ui: &mut Ui) {
        if let Some(digit) = id.strip_prefix("tab.select.") {
            self.select_tab_by_number(digit);
            return;
        }
        if self.run_view_command(id) {
            return;
        }
        if let Some(path) = id.strip_prefix("tree.new_tab:") {
            self.new_tab(PathBuf::from(path));
            return;
        }
        match id {
            "file.new_tab" => self.new_tab(self.location().to_path_buf()),
            "file.close_tab" => self.close_tab(self.active),
            "file.new_window" => self.new_window(),
            "file.open_terminal" => self.open_terminal(),
            "file.copy_folder_path" => ui.copy(&places::address_text(self.location())),
            "file.copy_paths" => self.copy_paths(ui),
            "file.open" => {
                if let Some(index) = self.tab().main_index() {
                    self.open(index);
                }
            }
            "file.open_in_new_tab" => self.open_selected_in_new_tab(),
            "file.rename" => self.start_rename(),
            "file.finish_rename" => self.finish_rename(),
            "file.cancel_rename" => self.renaming = None,
            "file.delete" => self.delete_selected(),
            "file.restore" => self.restore_selected(),
            "file.empty_trash" => self.confirm = Some(Confirm::EmptyTrash),
            "file.exit" => std::process::exit(0),
            "edit.cut" => self.copy(ui, true),
            "edit.copy" => self.copy(ui, false),
            "edit.paste" => self.paste(ui),
            "selection.all" => {
                let names = self.tab().names();
                self.tab_mut().selection.select_all(&names);
            }
            "selection.none" => self.tab_mut().selection.clear(),
            "view.toolbar" => self.layout.toolbar = !self.layout.toolbar,
            "view.address_bar" => self.layout.address_bar = !self.layout.address_bar,
            "view.folders" => self.layout.folders = !self.layout.folders,
            "view.display_window" => self.layout.display_window = !self.layout.display_window,
            "view.status_bar" => self.layout.status_bar = !self.layout.status_bar,
            "view.show_hidden" => {
                self.show_hidden = !self.show_hidden;
                self.reload();
            }
            "view.refresh" => self.reload(),
            "go.back" => self.go_back(),
            "go.forward" => self.go_forward(),
            "go.up" => self.go_up(),
            "go.home" => self.go(self.home.clone()),
            "go.this_pc" => self.go(places::this_pc()),
            "go.trash" => self.go(self.trash_files()),
            "go.desktop" => self.go_user_dir("Desktop"),
            "go.documents" => self.go_user_dir("Documents"),
            "go.downloads" => self.go_user_dir("Downloads"),
            "go.music" => self.go_user_dir("Music"),
            "go.pictures" => self.go_user_dir("Pictures"),
            "go.videos" => self.go_user_dir("Videos"),
            "go.address" => {
                // Começa vazio (o caminho atual aparece apagado): o que for digitado
                // substitui o caminho, como no Explorer++ (lá o texto fica escolhido).
                self.address.clear();
                ui.focus_text("address");
            }
            "tab.next" => self.switch_tab((self.active + 1) % self.tabs.len()),
            "tab.previous" => self.switch_tab((self.active + self.tabs.len() - 1) % self.tabs.len()),
            "actions.new_folder" => self.new_folder(),
            "help.about" => self.about_open = true,
            _ => {}
        }
    }

    /// Os comandos de visão: modo (`view.mode.tiles`, `view.next_mode`), ordem
    /// (`sort.size`, `sort.ascending`), grupos (`group.type`) e colunas
    /// (`column.owner` mostra/esconde). Devolve se era um deles.
    fn run_view_command(&mut self, id: &str) -> bool {
        if let Some(mode) = id.strip_prefix("view.mode.").and_then(ViewMode::from_id) {
            self.tab_mut().view = mode;
        } else if id == "view.next_mode" {
            let next = self.tab().view.next();
            self.tab_mut().view = next;
        } else if let Some(column) = id.strip_prefix("sort.").and_then(Column::from_id) {
            self.sort_by(column);
        } else if id == "sort.ascending" || id == "sort.descending" {
            self.tab_mut().ascending = id == "sort.ascending";
            self.arrange();
        } else if let Some(group) = id.strip_prefix("group.").and_then(GroupBy::from_id) {
            self.tab_mut().group_by = group;
            self.arrange();
        } else if let Some(column) = id.strip_prefix("column.").and_then(Column::from_id) {
            self.toggle_column(column);
        } else if id == "view.select_columns" {
            self.columns_dialog = Some(0);
        } else {
            return false;
        }
        true
    }

    /// Ordena pela coluna; se já era ela, inverte (como o clique no título).
    pub fn sort_by(&mut self, column: Column) {
        let tab = self.tab_mut();
        if tab.sort == column {
            tab.ascending = !tab.ascending;
        } else {
            tab.sort = column;
            tab.ascending = true;
        }
        self.arrange();
    }

    /// Ordena os itens da aba de novo (a escolha é pelo nome: continua valendo).
    pub fn arrange(&mut self) {
        let (sort, ascending) = (self.tab().sort, self.tab().ascending);
        let mut entries = std::mem::take(&mut self.tab_mut().entries);
        sort_entries(&mut entries, sort, ascending, &self.owners);
        self.tab_mut().entries = entries;
        self.renaming = None;
    }

    /// Mostra ou esconde uma coluna (o nome fica sempre).
    pub fn toggle_column(&mut self, column: Column) {
        if column == Column::Name {
            return;
        }
        for setting in &mut self.columns {
            if setting.column == column {
                setting.visible = !setting.visible;
            }
        }
    }

    /// Troca a coluna `index` de lugar com a de cima (`up`) ou a de baixo. Devolve o
    /// lugar novo dela.
    pub fn move_column(&mut self, index: usize, up: bool) -> usize {
        let target = if up {
            index.saturating_sub(1)
        } else {
            (index + 1).min(self.columns.len().saturating_sub(1))
        };
        self.columns.swap(index, target);
        target
    }

    /// `Ctrl+1`..`Ctrl+8` vão para a aba com o número; `Ctrl+9`, para a última.
    fn select_tab_by_number(&mut self, digit: &str) {
        let Ok(number) = digit.parse::<usize>() else {
            return;
        };
        let index = if number == 9 {
            self.tabs.len() - 1
        } else {
            number - 1
        };
        self.switch_tab(index);
    }

    /// Os atalhos do teclado viram comandos. Com um campo de texto em uso (endereço,
    /// renomear) ou um menu aberto, as teclas são deles.
    fn keyboard(&mut self, ui: &mut Ui) {
        let dialog_open = self.confirm.is_some() || self.about_open || self.columns_dialog.is_some();
        if ui.typing() || self.menu.is_open() || dialog_open {
            return;
        }
        for key in ui.input().key_presses.clone() {
            if let Some(command) = shortcut_command(&key) {
                self.actions.push(Action::Command(command));
            }
        }
    }

    /// A janela inteira, de cima para baixo (cada parte no seu arquivo).
    fn layout(&mut self, ui: &mut Ui) {
        let menus = menu_items::menu_bar(self);
        self.menu.bar(ui, &menus);
        if self.layout.toolbar {
            crate::toolbar::main_toolbar(self, ui);
        }
        if self.layout.address_bar {
            crate::toolbar::address_bar(self, ui);
        }
        if self.layout.status_bar {
            ui.bottom_panel(crate::style::STATUS_H, crate::style::BAR_BG, |ui| {
                crate::status_bar::draw(self, ui)
            });
        }
        if self.layout.display_window {
            let mut height = self.layout.display_height;
            ui.resizable_bottom_panel("display", &mut height, 48.0, 300.0, crate::style::BAR_BG, |ui| {
                crate::display_window::draw(self, ui)
            });
            self.layout.display_height = height;
        }
        if self.layout.folders {
            let mut width = self.layout.folders_width;
            ui.resizable_sidebar("folders", &mut width, 120.0, 600.0, crate::style::PANE_BG, |ui| {
                crate::folders_pane::draw(self, ui)
            });
            self.layout.folders_width = width;
        }
        crate::tab_bar::draw(self, ui);
        crate::file_view::draw(self, ui);
    }

    /// As caixas de pergunta e o "About", por cima da janela.
    fn dialogs(&mut self, ui: &mut Ui) {
        if let Some(confirm) = self.confirm.clone() {
            let question = match &confirm {
                Confirm::EmptyTrash => "Permanently delete everything in the Trash?".to_string(),
                Confirm::DeleteForever(names) => {
                    format!("Permanently delete {}?", items_label(names.len()))
                }
            };
            let mut answer = None;
            let close = ui.dialog("Delete", 420.0, 150.0, |ui| {
                ui.label(&question);
                ui.row(|ui| {
                    if ui.accent_button("Delete").clicked {
                        answer = Some(true);
                    }
                    if ui.button("Cancel").clicked {
                        answer = Some(false);
                    }
                });
            });
            match answer {
                Some(true) => self.confirmed(),
                Some(false) => self.confirm = None,
                None if close => self.confirm = None,
                None => {}
            }
        }
        if self.columns_dialog.is_some() {
            crate::columns_dialog::draw(self, ui);
        }
        if self.about_open {
            let close = ui.dialog("About Clover Files", 380.0, 150.0, |ui| {
                ui.label(&format!("Clover Files {}", env!("CARGO_PKG_VERSION")));
                ui.label_dim("A file manager for the Clover desktop.");
            });
            if close {
                self.about_open = false;
            }
        }
    }
}

impl App for Explorer {
    fn title(&self) -> String {
        self.title_of(self.location())
    }

    fn app_id(&self) -> String {
        "clover-files".into()
    }

    fn size(&self) -> (u32, u32) {
        (1000, 640)
    }

    fn set_waker(&mut self, waker: Waker) {
        self.thumbs.start(waker.clone());
        self.drives.start(waker.clone());
        self.waker = Some(waker);
    }

    /// Miniaturas prontas, discos lidos e cópias terminadas pedem desenho.
    fn tick(&mut self) -> bool {
        let mut changed = self.thumbs.collect();
        if self.drives.collect() {
            // Os discos aparecem em This PC e na árvore.
            if self.in_virtual() {
                self.reload();
            }
            changed = true;
        }
        if let Some(result) = self.job.as_ref().and_then(Job::finished) {
            self.job = None;
            self.message = Some(match result {
                Ok(count) => format!("Done: {}", items_label(count)),
                Err(e) => format!("Stopped: {e}"),
            });
            self.reload();
            changed = true;
        }
        changed
    }

    fn ui(&mut self, ui: &mut Ui) {
        if let Some(list) = ui.input().pasted_files.clone() {
            self.pasted(list);
        }
        self.keyboard(ui);
        self.layout(ui);
        self.dialogs(ui);
        if let Some(id) = self.menu.show(ui) {
            self.actions.push(Action::Command(id));
        }
        self.run_actions(ui);
    }
}

/// A pasta pessoal (`$HOME`).
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}
