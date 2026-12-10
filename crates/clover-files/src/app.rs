//! O estado do gerenciador de arquivos (`Explorer`) e o que ele faz quando um comando
//! chega: navegar, abas, mostrar/esconder partes. As ações sobre arquivos (abrir,
//! renomear, copiar, apagar) ficam em `actions.rs`; o desenho, nos arquivos de cada
//! parte da tela (`toolbar.rs`, `folders_pane.rs`, `file_view.rs`...).

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use clover_ui::{App, MenuState, Ui, Waker};

use crate::arrange::{GroupBy, sort_entries};
use crate::bookmark_dialogs::{BookmarkEdit, ManageBookmarks};
use crate::bookmarks::{self, Bookmark};
use crate::color_rules::{ColorRule, parse_rules};
use crate::colors_dialog::ColorsDialog;
use crate::columns::{Column, ColumnSetting, default_columns};
use crate::commands::{Action, shortcut_command};
use crate::drives::DriveScan;
use crate::file_tools::{DestroyDialog, MergeDialog, SplitDialog};
use crate::folder_listing::ListingDialog;
use crate::folder_picker::FolderPicker;
use crate::icons::Icons;
use crate::listing::{Entry, folder_entry, kind_label, read_dir, user_dirs};
use crate::ops::{Job, items_label};
use crate::options::OptionsDialog;
use crate::pattern_dialog::{PatternDialog, PatternKind};
use crate::permissions_dialog::PermissionsDialog;
use crate::program_dialog::ProgramEdit;
use crate::programs::{self, Program};
use crate::properties::Properties;
use crate::search_dialog::SearchDialog;
use crate::tab::{Filter, Tab, active_after_close, active_after_move, tabs_after_closing_others};
use crate::tab_state::{self, SavedTab};
use crate::task::Task;
use crate::thumbs::Thumbnails;
use crate::tree::{FolderTree, Root};
use crate::undo::UndoStep;
use crate::users::read_user_names;
use crate::view_mode::ViewMode;
use crate::wildcard::matches_any;
use crate::{menu_items, places, trash};

/// Quais partes da janela aparecem (menu View) e o tamanho das que se arrastam.
pub struct Layout {
    pub toolbar: bool,
    pub address_bar: bool,
    pub folders: bool,
    pub display_window: bool,
    pub status_bar: bool,
    /// As barras de favoritos, de discos e de programas (`bars.rs`).
    pub bookmarks_bar: bool,
    pub drives_bar: bool,
    pub application_bar: bool,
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

/// Itens sendo arrastados com o mouse dentro da janela.
pub struct Drag {
    pub paths: Vec<PathBuf>,
    /// Onde o botão foi apertado (pontos da janela): o arrastar só começa depois de
    /// andar alguns pontos (senão é um clique).
    pub start: (f32, f32),
    pub active: bool,
}

/// Quantos pontos o mouse anda antes de um clique virar arrastar.
const DRAG_THRESHOLD: f32 = 6.0;

/// Uma pergunta antes de apagar de vez.
#[derive(Clone, Debug, PartialEq)]
pub enum Confirm {
    EmptyTrash,
    /// Itens da lixeira (pelo nome lá dentro).
    DeleteForever(Vec<String>),
    /// Shift+Delete fora da lixeira: apagar de vez, sem passar por ela.
    DeletePermanently(Vec<PathBuf>),
}

/// O que fazer com os arquivos que chegarem da área de transferência.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PasteKind {
    /// Copiar ou mover (conforme foi copiado ou recortado).
    Files,
    /// Criar atalhos (links simbólicos) para eles.
    Shortcut,
    /// Criar links físicos (só arquivos).
    HardLink,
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
    /// As setas mudaram o item escolhido: a lista rola até ele aparecer.
    pub reveal_main: bool,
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
    /// As abas como foram gravadas da última vez (`tab_state.rs`).
    pub saved_tabs: String,
    /// A aba sendo arrastada para outro lugar na barra (o lugar atual dela).
    pub tab_drag: Option<usize>,
    /// Renomeando uma aba: qual e o nome sendo digitado.
    pub tab_rename: Option<(usize, String)>,
    /// As ações que dá para desfazer (a última no fim).
    pub undo: Vec<UndoStep>,
    /// O que fazer com o próximo colar.
    pub paste_kind: PasteKind,
    /// A caixa "Copy To Folder" / "Move To Folder" aberta.
    pub picker: Option<FolderPicker>,
    /// A caixa de propriedades aberta.
    pub properties: Option<Properties>,
    /// `--properties <caminho>`: a janela mostra só a caixa de propriedades deste
    /// item (a área de trabalho usa) e o programa termina quando ela fecha.
    pub properties_only: Option<PathBuf>,
    /// A caixa de padrão aberta (Wildcard Select/Deselect, Filter).
    pub pattern_dialog: Option<PatternDialog>,
    /// Itens sendo arrastados (dentro da janela).
    pub drag: Option<Drag>,
    /// A pasta sob o mouse durante um arrasto (as linhas marcam neste quadro) e a do
    /// quadro anterior (a barra de status mostra "Move to ..."; arquivos soltos por
    /// outro app vão para ela).
    pub drop_target: Option<PathBuf>,
    pub last_drop_target: Option<PathBuf>,
    /// A pasta sob um arrasto de outro app no último quadro em que ele estava por
    /// cima (a lista solta chega depois que o arrasto já saiu).
    pub outside_target: Option<PathBuf>,
    /// Os favoritos e os botões de programas, e como foram gravados da última vez.
    pub bookmarks: Vec<Bookmark>,
    pub saved_bookmarks: String,
    pub programs: Vec<Program>,
    pub saved_programs: String,
    /// As caixas dos favoritos e dos programas abertas.
    pub bookmark_edit: Option<BookmarkEdit>,
    pub manage_bookmarks: Option<ManageBookmarks>,
    pub program_edit: Option<ProgramEdit>,
    /// As cores por regra (`files.color_rules`).
    pub color_rules: Vec<ColorRule>,
    /// Dividir, juntar ou destruir em andamento.
    pub task: Option<Task>,
    /// As caixas das ferramentas abertas.
    pub search_dialog: Option<SearchDialog>,
    pub split_dialog: Option<SplitDialog>,
    pub merge_dialog: Option<MergeDialog>,
    pub destroy_dialog: Option<DestroyDialog>,
    pub listing_dialog: Option<ListingDialog>,
    pub permissions_dialog: Option<PermissionsDialog>,
    pub options_dialog: Option<OptionsDialog>,
    pub colors_dialog: Option<ColorsDialog>,
}

impl Explorer {
    pub fn new(start: Option<PathBuf>) -> Explorer {
        let home = home_dir();
        let config = clover_config::Config::load();
        // Sem pasta dada, as abas da última vez (opção `files.restore_tabs`).
        let saved = if start.is_none() && config.files.restore_tabs {
            tab_state::load(&tab_state::state_file())
        } else {
            Vec::new()
        };
        let start = start.unwrap_or_else(|| places::start_place(&config.files.start, &home));
        let mut explorer = Explorer {
            home,
            tabs: vec![Tab::new(start.clone())],
            active: 0,
            show_hidden: config.files.show_hidden,
            layout: Layout {
                toolbar: config.files.toolbar,
                address_bar: config.files.address_bar,
                folders: config.files.folders,
                display_window: config.files.display_window,
                status_bar: config.files.status_bar,
                bookmarks_bar: config.files.bookmarks_bar,
                drives_bar: config.files.drives_bar,
                application_bar: config.files.application_bar,
                folders_width: 220.0,
                display_height: 76.0,
            },
            address: String::new(),
            tree: FolderTree::default(),
            menu: MenuState::default(),
            renaming: None,
            confirm: None,
            about_open: false,
            reveal_main: false,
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
            saved_tabs: String::new(),
            tab_drag: None,
            tab_rename: None,
            undo: Vec::new(),
            paste_kind: PasteKind::Files,
            picker: None,
            properties: None,
            properties_only: None,
            pattern_dialog: None,
            drag: None,
            drop_target: None,
            last_drop_target: None,
            outside_target: None,
            bookmarks: bookmarks::load(&bookmarks::bookmarks_file()),
            saved_bookmarks: String::new(),
            programs: programs::load(&programs::programs_file()),
            saved_programs: String::new(),
            bookmark_edit: None,
            manage_bookmarks: None,
            program_edit: None,
            color_rules: parse_rules(&config.files.color_rules),
            task: None,
            search_dialog: None,
            split_dialog: None,
            merge_dialog: None,
            destroy_dialog: None,
            listing_dialog: None,
            permissions_dialog: None,
            options_dialog: None,
            colors_dialog: None,
        };
        explorer.saved_bookmarks = bookmarks::to_text(&explorer.bookmarks);
        explorer.saved_programs = programs::to_text(&explorer.programs);
        explorer.load(start);
        explorer.restore_tabs(&saved);
        explorer.saved_tabs = explorer.tabs_text();
        explorer
    }

    /// Troca as abas pelas guardadas (se houver), cada uma já lida.
    fn restore_tabs(&mut self, saved: &[SavedTab]) {
        if saved.is_empty() {
            return;
        }
        self.tabs = saved.iter().map(SavedTab::to_tab).collect();
        for index in 0..self.tabs.len() {
            self.active = index;
            let location = self.tabs[index].location.clone();
            self.load(location);
        }
        self.active = saved.iter().position(|t| t.active).unwrap_or(0);
        self.reload();
    }

    /// As abas no formato do arquivo (para saber se mudaram desde a última gravação).
    fn tabs_text(&self) -> String {
        let mut saved = Vec::new();
        for (index, tab) in self.tabs.iter().enumerate() {
            saved.push(SavedTab::from_tab(tab, index == self.active));
        }
        tab_state::to_text(&saved)
    }

    /// Grava as abas se mudaram (lugar, modo, travas...): a janela pode fechar a
    /// qualquer momento.
    fn save_tabs_if_changed(&mut self) {
        let text = self.tabs_text();
        if text == self.saved_tabs {
            return;
        }
        let saved = tab_state::parse(&text);
        if let Err(e) = tab_state::save(&tab_state::state_file(), &saved) {
            eprintln!("clover-files: cannot save the tabs: {e}");
        }
        self.saved_tabs = text;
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
                // Filtro da aba: os arquivos que não casam saem (as pastas ficam,
                // para continuar dando para navegar).
                if let Some(filter) = &self.tab().filter {
                    entries
                        .retain(|e| e.is_dir || matches_any(&filter.pattern, &e.name, filter.case_sensitive));
                }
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
        // Aba com o endereço travado: o lugar novo abre numa aba nova.
        if self.tab().address_locked {
            self.new_tab(place);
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
        if self.tabs.len() < 2 || index >= self.tabs.len() || self.tabs[index].locked {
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
                Action::Reveal(path) => self.reveal(path),
                Action::Open(index) => self.open(index),
                Action::SwitchTab(index) => self.switch_tab(index),
                Action::CloseTab(index) => self.close_tab(index),
                Action::MoveTab { from, to } => self.move_tab(from, to),
                Action::Drop { paths, target, copy } => self.drop_into(paths, target, copy),
                Action::TabMenu { index, x, y } => {
                    let items = menu_items::tab_menu(self, index);
                    self.menu.open_at(x, y, items);
                }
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
                Action::BookmarkMenu { index, x, y } => {
                    let items = menu_items::bookmark_menu(index);
                    self.menu.open_at(x, y, items);
                }
                Action::ProgramMenu { index, x, y } => {
                    let items = menu_items::program_menu(self, index);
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
        if self.run_view_command(id)
            || self.run_tab_command(id)
            || self.run_favorites_command(id)
            || self.run_tools_command(id)
        {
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
            "edit.undo" => self.undo_last(),
            "edit.paste_shortcut" => self.paste_as(ui, PasteKind::Shortcut),
            "edit.paste_hard_link" => self.paste_as(ui, PasteKind::HardLink),
            "edit.copy_to" => self.open_picker(false),
            "edit.move_to" => self.open_picker(true),
            "file.delete_permanently" => self.delete_permanently(),
            "file.properties" => self.open_properties(),
            "edit.cut" => self.copy(ui, true),
            "edit.copy" => self.copy(ui, false),
            "edit.paste" => self.paste(ui),
            "selection.all" => {
                let names = self.tab().names();
                self.tab_mut().selection.select_all(&names);
            }
            "selection.none" => self.tab_mut().selection.clear(),
            "selection.invert" => {
                let names = self.tab().names();
                self.tab_mut().selection.invert(&names);
            }
            "selection.same_type" => self.select_same_type(),
            "selection.wildcard" => self.pattern_dialog = Some(PatternDialog::new(PatternKind::Select, self)),
            "selection.wildcard_deselect" => {
                self.pattern_dialog = Some(PatternDialog::new(PatternKind::Deselect, self));
            }
            "view.filter" => self.pattern_dialog = Some(PatternDialog::new(PatternKind::Filter, self)),
            "view.clear_filter" => {
                self.tab_mut().filter = None;
                self.reload();
            }
            "view.show_hidden" => {
                self.show_hidden = !self.show_hidden;
                self.remember("show_hidden", self.show_hidden);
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

    /// Mostrar/esconder as partes da janela (menu View), lembrado no `settings.lua`
    /// para a próxima vez (`view.toolbar` → `files.toolbar`). Devolve se era um deles.
    fn run_layout_command(&mut self, id: &str) -> bool {
        let Some(name) = id.strip_prefix("view.") else {
            return false;
        };
        let layout = &mut self.layout;
        let part = match name {
            "toolbar" => &mut layout.toolbar,
            "address_bar" => &mut layout.address_bar,
            "folders" => &mut layout.folders,
            "display_window" => &mut layout.display_window,
            "status_bar" => &mut layout.status_bar,
            "bookmarks_bar" => &mut layout.bookmarks_bar,
            "drives_bar" => &mut layout.drives_bar,
            "application_bar" => &mut layout.application_bar,
            _ => return false,
        };
        *part = !*part;
        let on = *part;
        self.remember(name, on);
        true
    }

    /// Os comandos das ferramentas (menus File, Actions e Tools). Devolve se era um
    /// deles.
    fn run_tools_command(&mut self, id: &str) -> bool {
        match id {
            "tools.search" => self.open_search(),
            "tools.colors" => self.open_colors_dialog(),
            "tools.options" => self.open_options(),
            "actions.split" => self.open_split_dialog(),
            "actions.merge" => self.open_merge_dialog(),
            "actions.destroy" => self.open_destroy_dialog(),
            "file.save_listing" => self.open_listing_dialog(),
            "file.permissions" => self.open_permissions_dialog(),
            _ => return self.run_layout_command(id),
        }
        true
    }

    /// Escolhe todos os itens do mesmo tipo do escolhido (Select All Of Same Type).
    fn select_same_type(&mut self) {
        let Some(index) = self.tab().main_index() else {
            return;
        };
        let kind = kind_label(&self.tab().entries[index]);
        let same: Vec<String> = self
            .tab()
            .entries
            .iter()
            .filter(|e| kind_label(e) == kind)
            .map(|e| e.name.clone())
            .collect();
        self.tab_mut().selection.change_many(&same, true);
    }

    /// O padrão da caixa foi aceito: escolhe, tira da escolha ou filtra.
    pub fn apply_pattern(&mut self, kind: PatternKind, pattern: &str, case_sensitive: bool) {
        let pattern = pattern.trim().to_string();
        if kind == PatternKind::Filter {
            self.tab_mut().filter = (!pattern.is_empty()).then_some(Filter {
                pattern,
                case_sensitive,
            });
            self.reload();
            return;
        }
        let matching: Vec<String> = self
            .tab()
            .entries
            .iter()
            .filter(|e| matches_any(&pattern, &e.name, case_sensitive))
            .map(|e| e.name.clone())
            .collect();
        self.tab_mut()
            .selection
            .change_many(&matching, kind == PatternKind::Select);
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

    /// Os comandos do menu de uma aba, com o número dela no fim
    /// (`tab.duplicate.2`). Devolve se era um deles.
    fn run_tab_command(&mut self, id: &str) -> bool {
        let Some((name, number)) = id.rsplit_once('.') else {
            return false;
        };
        let Ok(index) = number.parse::<usize>() else {
            return false;
        };
        if index >= self.tabs.len() {
            return false;
        }
        match name {
            "tab.duplicate" => self.duplicate_tab(index),
            "tab.open_parent" => {
                if let Some(parent) = places::parent(&self.tabs[index].location) {
                    self.new_tab(parent);
                }
            }
            "tab.refresh" => {
                self.switch_tab(index);
                self.reload();
            }
            "tab.rename" => {
                let name = self.tab_title(index);
                self.tab_rename = Some((index, name));
            }
            "tab.lock" => self.tabs[index].locked = !self.tabs[index].locked,
            "tab.lock_address" => {
                let tab = &mut self.tabs[index];
                tab.address_locked = !tab.address_locked;
                // Endereço travado também trava a aba (como no Explorer++).
                tab.locked = tab.address_locked || tab.locked;
            }
            "tab.close" => self.close_tab(index),
            "tab.close_others" => self.close_tabs_except(index, false),
            "tab.close_right" => self.close_tabs_except(index, true),
            _ => return false,
        }
        true
    }

    /// O nome mostrado numa aba: o dado pelo usuário ou o do lugar.
    pub fn tab_title(&self, index: usize) -> String {
        let tab = &self.tabs[index];
        match &tab.custom_name {
            Some(name) => name.clone(),
            None => self.title_of(&tab.location),
        }
    }

    /// Uma aba igual à `index` logo depois dela (o histórico não vai junto, como no
    /// Explorer++).
    fn duplicate_tab(&mut self, index: usize) {
        let mut copy = Tab::new(self.tabs[index].location.clone());
        let original = &self.tabs[index];
        copy.view = original.view;
        copy.sort = original.sort;
        copy.ascending = original.ascending;
        copy.group_by = original.group_by;
        copy.custom_name = original.custom_name.clone();
        self.tabs.insert(index + 1, copy);
        self.active = index + 1;
        self.reload();
    }

    /// Fecha as outras abas (ou só as da direita), menos as travadas. A aba `keep`
    /// fica aberta.
    fn close_tabs_except(&mut self, keep: usize, only_right: bool) {
        let locked: Vec<bool> = self.tabs.iter().map(|t| t.locked).collect();
        let (kept, new_active) = tabs_after_closing_others(&locked, keep, only_right);
        let old_tabs = std::mem::take(&mut self.tabs);
        for (index, tab) in old_tabs.into_iter().enumerate() {
            if kept.contains(&index) {
                self.tabs.push(tab);
            }
        }
        self.active = new_active;
        self.reload();
    }

    /// Leva a aba `from` para o lugar `to` (arrastando na barra).
    fn move_tab(&mut self, from: usize, to: usize) {
        if from >= self.tabs.len() || to >= self.tabs.len() || from == to {
            return;
        }
        let tab = self.tabs.remove(from);
        self.tabs.insert(to, tab);
        self.active = active_after_move(self.active, from, to);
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
        let dialog_open = self.confirm.is_some()
            || self.about_open
            || self.columns_dialog.is_some()
            || self.tab_rename.is_some()
            || self.picker.is_some()
            || self.properties.is_some()
            || self.pattern_dialog.is_some()
            || self.bookmark_edit.is_some()
            || self.manage_bookmarks.is_some()
            || self.program_edit.is_some()
            || self.tool_dialog_open();
        if ui.typing() || self.menu.is_open() || dialog_open {
            return;
        }
        for key in ui.input().key_presses.clone() {
            if let Some(command) = shortcut_command(&key) {
                self.actions.push(Action::Command(command));
            }
        }
    }

    /// Alguma caixa das ferramentas está aberta (as teclas são dela).
    fn tool_dialog_open(&self) -> bool {
        self.search_dialog.is_some()
            || self.split_dialog.is_some()
            || self.merge_dialog.is_some()
            || self.destroy_dialog.is_some()
            || self.listing_dialog.is_some()
            || self.permissions_dialog.is_some()
            || self.options_dialog.is_some()
            || self.colors_dialog.is_some()
    }

    /// Arrastando (dentro da janela, ou outro app por cima dela).
    pub fn dragging(&self, ui: &Ui) -> bool {
        self.drag.as_ref().is_some_and(|d| d.active) || ui.input().drag_over
    }

    /// Os itens arrastados agora (vazio quando o arrasto vem de outro app).
    pub fn dragged_paths(&self) -> &[PathBuf] {
        match &self.drag {
            Some(drag) => &drag.paths,
            None => &[],
        }
    }

    /// Começou a apertar em itens: guarda para um possível arrastar.
    pub fn press_on_items(&mut self, paths: Vec<PathBuf>, at: (f32, f32)) {
        if self.in_virtual() {
            return;
        }
        self.drag = Some(Drag {
            paths,
            start: at,
            active: false,
        });
    }

    /// Antes de desenhar: o arrastar começa depois de andar alguns pontos; saindo da
    /// janela, vira um arrasto do Wayland (outro app recebe os arquivos).
    fn update_drag(&mut self, ui: &mut Ui) {
        let Some(drag) = &mut self.drag else {
            return;
        };
        if !ui.input().button_down {
            return;
        }
        let (width, height) = ui.window_size();
        let pointer = ui.pointer_in_window();
        let outside = match pointer {
            None => true,
            Some((x, y)) => x < 0.0 || y < 0.0 || x >= width || y >= height,
        };
        if let Some((x, y)) = pointer {
            let moved = (x - drag.start.0).abs().max((y - drag.start.1).abs());
            if moved > DRAG_THRESHOLD {
                drag.active = true;
            }
        }
        if drag.active && outside {
            let paths = drag.paths.clone();
            self.drag = None;
            ui.start_drag_files(paths);
        }
    }

    /// Depois de desenhar: soltou o botão em cima de uma pasta? Move (com Ctrl,
    /// copia). Guarda a pasta sob o mouse para o próximo quadro.
    fn finish_drag(&mut self, ui: &mut Ui) {
        let target_now = if self.dragging(ui) {
            self.drop_target.clone()
        } else {
            None
        };
        // A barra de status é desenhada antes da lista: com a pasta-alvo nova, mais
        // um desenho para ela mostrar "Move to" certo.
        if target_now != self.last_drop_target {
            ui.request_repaint();
        }
        self.last_drop_target = target_now;
        if ui.input().drag_over {
            self.outside_target = self.drop_target.clone();
        }
        if ui.input().drag_over || ui.input().button_down {
            return;
        }
        let Some(drag) = self.drag.take() else {
            return;
        };
        if let (true, Some(target)) = (drag.active, self.drop_target.clone()) {
            let copy = ui.input().ctrl;
            self.actions.push(Action::Drop {
                paths: drag.paths,
                target,
                copy,
            });
        }
    }

    /// Outro app soltou arquivos na janela: copia para a pasta onde caíram (ou para a
    /// mostrada).
    fn dropped_from_outside(&mut self, list: clover_ui::FileList) {
        let target = match self.outside_target.take() {
            Some(folder) => folder,
            None if self.in_virtual() || self.in_trash() => return,
            None => self.location().to_path_buf(),
        };
        self.drop_into(list.paths, target, true);
    }

    /// Soltou itens numa pasta: na lixeira, apaga; senão move (ou copia).
    pub fn drop_into(&mut self, paths: Vec<PathBuf>, target: PathBuf, copy: bool) {
        if target == self.trash_files() {
            self.move_to_trash(&paths);
            return;
        }
        self.start_job(paths, target, !copy);
    }

    /// Uma pasta sob o mouse pode receber o arrasto (não é um dos itens arrastados
    /// nem This PC).
    pub fn can_drop_on(&self, folder: &Path) -> bool {
        let dragged = self.dragged_paths();
        let inside_dragged = dragged.iter().any(|d| folder.starts_with(d));
        !places::is_virtual(folder) && !inside_dragged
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
        if self.layout.bookmarks_bar {
            crate::bars::bookmarks_bar(self, ui);
        }
        if self.layout.drives_bar {
            crate::bars::drives_bar(self, ui);
        }
        if self.layout.application_bar {
            crate::bars::application_bar(self, ui);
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
                Confirm::DeletePermanently(paths) => {
                    format!(
                        "Permanently delete {}? This cannot be undone.",
                        items_label(paths.len())
                    )
                }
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
        if self.tab_rename.is_some() {
            crate::tab_bar::rename_dialog(self, ui);
        }
        if self.picker.is_some() {
            crate::folder_picker::draw(self, ui);
        }
        if self.properties.is_some() {
            crate::properties::draw(self, ui);
        }
        if self.pattern_dialog.is_some() {
            crate::pattern_dialog::draw(self, ui);
        }
        if self.bookmark_edit.is_some() {
            crate::bookmark_dialogs::edit_dialog(self, ui);
        }
        if self.manage_bookmarks.is_some() {
            crate::bookmark_dialogs::manage_dialog(self, ui);
        }
        if self.program_edit.is_some() {
            crate::program_dialog::draw(self, ui);
        }
        self.tool_dialogs(ui);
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

impl Explorer {
    /// O modo `--properties`: só a caixa de propriedades; fechada, o programa termina.
    fn properties_window(&mut self, ui: &mut Ui) {
        if self.properties.is_none()
            && let Some(path) = self.properties_only.clone()
        {
            let waker = self.waker.clone();
            self.properties = Some(Properties::new(vec![path], &self.owners, waker));
        }
        crate::properties::draw(self, ui);
        if self.properties.is_none() {
            std::process::exit(0);
        }
    }

    /// As caixas das ferramentas (cada uma no seu arquivo).
    fn tool_dialogs(&mut self, ui: &mut Ui) {
        crate::search_dialog::draw(self, ui);
        crate::file_tools::split_dialog(self, ui);
        crate::file_tools::merge_dialog(self, ui);
        crate::file_tools::destroy_dialog(self, ui);
        crate::folder_listing::draw(self, ui);
        crate::permissions_dialog::draw(self, ui);
        crate::options::draw(self, ui);
        crate::colors_dialog::draw(self, ui);
    }
}

impl App for Explorer {
    fn title(&self) -> String {
        if let Some(path) = &self.properties_only {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_default();
            return format!("{name} Properties");
        }
        self.title_of(self.location())
    }

    fn app_id(&self) -> String {
        "clover-files".into()
    }

    fn size(&self) -> (u32, u32) {
        if self.properties_only.is_some() {
            // A caixa de propriedades (480×470) com uma margem.
            return (520, 510);
        }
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
        if let Some(message) = self.task.as_ref().and_then(Task::finished) {
            self.task_finished(message);
            changed = true;
        }
        // A busca acabou: os resultados aparecem.
        if let Some(search) = &mut self.search_dialog
            && search.collect()
        {
            changed = true;
        }
        if let Some(result) = self.job.as_ref().and_then(Job::finished) {
            self.job = None;
            self.job_finished(result);
            changed = true;
        }
        changed
    }

    fn ui(&mut self, ui: &mut Ui) {
        if self.properties_only.is_some() {
            self.properties_window(ui);
            return;
        }
        if let Some(list) = ui.input().pasted_files.clone() {
            self.pasted(list);
        }
        if let Some((list, _)) = ui.input().dropped_files.clone() {
            self.dropped_from_outside(list);
        }
        self.keyboard(ui);
        self.update_drag(ui);
        self.drop_target = None;
        self.layout(ui);
        self.finish_drag(ui);
        self.dialogs(ui);
        if let Some(id) = self.menu.show(ui) {
            self.actions.push(Action::Command(id));
        }
        self.run_actions(ui);
        self.save_tabs_if_changed();
        self.save_favorites_if_changed();
    }
}

/// A pasta pessoal (`$HOME`).
pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}
