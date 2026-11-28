//! Gerenciador de arquivos do clover, no estilo do Explorador do Windows 10 escuro:
//! faixa de opções recolhida (só as abas File, Home, View; abre ao clicar), barra com
//! voltar/avançar/subir, o caminho e a busca, abas de pastas, o painel de navegação
//! (Quick access, This PC, Trash) e a lista em detalhes ou em ícones grandes. A tela
//! This PC mostra as pastas do usuário e os discos com o espaço livre. Ícones do tema
//! (Win11-dark).
//!
//! Uso: `clover-files [pasta]` (sem pasta: o lugar da opção `files.start`, This PC).
//!
//! Partes:
//! - `main.rs`: o estado e as ações (abrir, renomear, copiar, colar, lixeira, abas);
//! - `view.rs`: o desenho da janela e da lista; `top.rs`: faixa de opções, endereço
//!   e abas; `nav.rs`: o painel da esquerda; `pc_view.rs`: as telas This PC e Quick
//!   access;
//! - `places.rs`: os lugares This PC e Quick access; `drives.rs`: os discos;
//!   `tabs.rs`: as abas;
//! - `kinds.rs`: qual ícone cada item usa; `icons.rs`: os ícones do tema;
//! - `listing.rs`: ler pastas; `selection.rs`: os itens escolhidos;
//! - `ops.rs`: copiar e mover (numa thread); `trash.rs`: a lixeira;
//! - `thumbs.rs`: miniaturas das fotos (numa thread).

mod drives;
mod icons;
mod kinds;
mod listing;
mod nav;
mod ops;
mod pc_view;
mod places;
mod selection;
mod tabs;
mod thumbs;
mod top;
mod trash;
mod view;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use clover_ui::{App, FileList, Key, Ui, Waker};

use clover_config::settings::{self, SettingValue};
use drives::DriveScan;
use icons::Icons;
use listing::{Entry, folder_entry, read_dir, unique_name, user_dirs};
use ops::{Job, items_label};
use selection::Selection;
use tabs::Tab;
use thumbs::Thumbnails;

/// Lista em detalhes ou ícones grandes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMode {
    Details,
    Icons,
}

/// As abas da faixa de opções (Computer aparece no lugar de Home em This PC e
/// Quick access, como no Windows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RibbonTab {
    File,
    Home,
    Computer,
    View,
}

impl RibbonTab {
    fn label(self) -> &'static str {
        match self {
            RibbonTab::File => "File",
            RibbonTab::Home => "Home",
            RibbonTab::Computer => "Computer",
            RibbonTab::View => "View",
        }
    }
}

/// A faixa de opções: recolhida (só as abas, o padrão do Windows), aberta por um
/// clique numa aba (fecha depois de usar um botão) ou fixa aberta (pela setinha).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ribbon {
    Collapsed,
    Peek,
    Pinned,
}

/// Pergunta antes de apagar de vez.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Confirm {
    EmptyTrash,
    DeleteForever(Vec<String>),
}

/// Itens sendo arrastados com o mouse.
struct Drag {
    names: Vec<String>,
    /// Onde o botão foi apertado (o arrastar só começa depois de alguns pontos).
    start: (f32, f32),
    moving: bool,
    /// A pasta sob o mouse neste quadro (onde vai soltar).
    target: Option<PathBuf>,
}

struct Files {
    home: PathBuf,
    /// O lugar mostrado (uma pasta ou This PC / Quick access, ver `places.rs`).
    current: PathBuf,
    /// Lugares visitados (para voltar) e os de onde se voltou (para avançar).
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    /// As abas de pastas; a aberta (`active_tab`) vive nos três campos acima.
    tabs: Vec<Tab>,
    active_tab: usize,
    entries: Vec<Entry>,
    selection: Selection,
    show_hidden: bool,
    view: ViewMode,
    ribbon_tab: RibbonTab,
    ribbon: Ribbon,
    /// O texto da barra de endereço, e se ela está virada campo de digitar.
    address: String,
    editing_address: bool,
    /// O texto da busca: só os itens com ele no nome aparecem.
    filter: String,
    /// Renomeando: (índice, nome novo, já pôs o foco no campo).
    renaming: Option<(usize, String, bool)>,
    message: Option<String>,
    /// Copiar ou mover em andamento.
    job: Option<Job>,
    drag: Option<Drag>,
    confirm: Option<Confirm>,
    /// Na lixeira: de onde veio cada item.
    origins: HashMap<String, PathBuf>,
    thumbs: Thumbnails,
    icons: Icons,
    /// A lixeira tem algo (o ícone dela fica cheio).
    trash_full: bool,
    /// Os discos (lidos numa thread).
    drives: DriveScan,
    /// As pastas fixadas no Quick access (opção `files.quick_access`).
    pinned: Vec<PathBuf>,
    /// Os grupos fechados na tela This PC (clicando no título).
    collapsed: Vec<String>,
    waker: Option<Waker>,
}

impl Files {
    fn new(start: Option<PathBuf>) -> Self {
        let home = home_dir();
        let config = clover_config::Config::load();
        let start = start.unwrap_or_else(|| places::start_place(&config.files.start, &home));
        let pinned = config
            .files
            .quick_access
            .iter()
            .map(|text| places::expand_home(text, &home))
            .collect();
        let mut files = Files {
            home,
            current: start.clone(),
            back: Vec::new(),
            forward: Vec::new(),
            tabs: vec![Tab::new(start.clone())],
            active_tab: 0,
            entries: Vec::new(),
            selection: Selection::default(),
            show_hidden: config.files.show_hidden,
            view: ViewMode::Details,
            ribbon_tab: RibbonTab::Home,
            ribbon: Ribbon::Collapsed,
            address: String::new(),
            editing_address: false,
            filter: String::new(),
            renaming: None,
            message: None,
            job: None,
            drag: None,
            confirm: None,
            origins: HashMap::new(),
            thumbs: Thumbnails::new(),
            icons: Icons::new(config.theme.icon_theme),
            trash_full: false,
            drives: DriveScan::new(),
            pinned,
            collapsed: Vec::new(),
            waker: None,
        };
        files.load(start);
        files
    }

    // ---------------------------------------------------------------------
    // Navegar
    // ---------------------------------------------------------------------

    /// Mostra uma pasta (sem mexer no histórico).
    fn load(&mut self, dir: PathBuf) {
        // Outra pasta: a busca começa vazia. Entrando em This PC, lê os discos de novo
        // (um pendrive pode ter chegado).
        if dir != self.current {
            self.filter.clear();
            if dir == places::this_pc() {
                self.drives.refresh();
            }
        }
        let listing = if places::is_virtual(&dir) {
            Ok(self.virtual_entries(&dir))
        } else {
            read_dir(&dir, self.show_hidden)
        };
        match listing {
            Ok(mut entries) => {
                let filter = self.filter.trim().to_lowercase();
                entries.retain(|e| filter.is_empty() || e.name.to_lowercase().contains(&filter));
                self.entries = entries;
                self.current = dir;
                self.message = None;
            }
            Err(e) => self.message = Some(format!("Cannot open {}: {e}", dir.display())),
        }
        self.address = self.address_text();
        self.editing_address = false;
        self.trash_full =
            std::fs::read_dir(trash::trash_dir().join("files")).is_ok_and(|mut items| items.next().is_some());
        self.selection.clear();
        self.renaming = None;
        self.confirm = None;
        self.load_origins();
    }

    /// Os itens de This PC (a pasta pessoal, as pastas do usuário e os discos) ou do
    /// Quick access (as pastas fixadas).
    fn virtual_entries(&self, place: &Path) -> Vec<Entry> {
        let trash = trash::trash_dir().join("files");
        let label = |path: &Path| places::title_of(path, &self.home, &trash);
        let mut entries = Vec::new();
        if place == places::quick_access() {
            for path in &self.pinned {
                entries.extend(folder_entry(path, &label(path)));
            }
            return entries;
        }
        entries.extend(folder_entry(&self.home, "Home"));
        for (name, path) in user_dirs(&self.home) {
            entries.extend(folder_entry(&path, &name));
        }
        for drive in &self.drives.list {
            entries.extend(folder_entry(&drive.path, &drive.name));
        }
        entries
    }

    /// O texto da barra de endereço quando vira campo de digitar.
    fn address_text(&self) -> String {
        if places::is_virtual(&self.current) {
            return self.title();
        }
        self.current.display().to_string()
    }

    /// Na lixeira, a coluna "Original location".
    fn load_origins(&mut self) {
        self.origins.clear();
        if !self.in_trash() {
            return;
        }
        let trash = trash::trash_dir();
        for entry in &self.entries {
            if let Some(path) = trash::original_path(&trash, &entry.name) {
                self.origins.insert(entry.name.clone(), path);
            }
        }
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
        if let Some(parent) = places::parent(&self.current, &self.home) {
            self.go(parent);
        }
    }

    /// Lê a pasta de novo, mantendo a escolha e a mensagem.
    fn reload(&mut self) {
        let selection = self.selection.clone();
        let message = self.message.clone();
        let dir = self.current.clone();
        self.load(dir);
        self.selection = selection;
        self.selection.keep_only(&self.names());
        if self.message.is_none() {
            self.message = message;
        }
    }

    /// A pasta mostrada é a da lixeira.
    fn in_trash(&self) -> bool {
        self.current == trash::trash_dir().join("files")
    }

    /// Mostrando This PC ou Quick access (não dá para criar, colar nem apagar).
    fn in_virtual(&self) -> bool {
        places::is_virtual(&self.current)
    }

    // ---------------------------------------------------------------------
    // Abas
    // ---------------------------------------------------------------------

    /// Guarda a aba aberta na lista (antes de abrir outra).
    fn save_tab(&mut self) {
        self.tabs[self.active_tab] = Tab {
            current: self.current.clone(),
            back: self.back.clone(),
            forward: self.forward.clone(),
        };
    }

    /// Mostra a aba `index` (sem guardar a de agora).
    fn show_tab(&mut self, index: usize) {
        self.active_tab = index;
        let tab = self.tabs[index].clone();
        self.back = tab.back;
        self.forward = tab.forward;
        self.load(tab.current);
    }

    fn switch_tab(&mut self, index: usize) {
        if index == self.active_tab || index >= self.tabs.len() {
            return;
        }
        self.save_tab();
        self.show_tab(index);
    }

    /// Abre uma aba nova (Ctrl+T, o "+") já mostrando `place`.
    fn new_tab(&mut self, place: PathBuf) {
        self.save_tab();
        self.tabs.push(Tab::new(place));
        self.show_tab(self.tabs.len() - 1);
    }

    /// Fecha uma aba (Ctrl+W, o "×", o botão do meio). A última não fecha.
    fn close_tab(&mut self, index: usize) {
        if self.tabs.len() < 2 || index >= self.tabs.len() {
            return;
        }
        self.save_tab();
        let next = tabs::active_after_close(self.active_tab, index, self.tabs.len());
        self.tabs.remove(index);
        self.show_tab(next);
    }

    /// O lugar mostrado por uma aba (a aberta está nos campos do `Files`).
    fn tab_place(&self, index: usize) -> PathBuf {
        if index == self.active_tab {
            return self.current.clone();
        }
        self.tabs[index].current.clone()
    }

    // ---------------------------------------------------------------------
    // Quick access
    // ---------------------------------------------------------------------

    fn is_pinned(&self, path: &Path) -> bool {
        self.pinned.iter().any(|p| p == path)
    }

    /// "Pin to Quick access": fixa as pastas escolhidas (ou a mostrada, sem escolha);
    /// se todas já estão fixadas, tira. Grava no `settings.lua`.
    fn toggle_pin(&mut self) {
        let mut folders: Vec<PathBuf> = self
            .selected_entries()
            .into_iter()
            .filter(|e| e.is_dir)
            .map(|e| e.path)
            .collect();
        if folders.is_empty() && !self.in_virtual() {
            folders.push(self.current.clone());
        }
        if folders.is_empty() {
            return;
        }
        let all_pinned = folders.iter().all(|f| self.is_pinned(f));
        let mut pinned = self.pinned.clone();
        if all_pinned {
            pinned.retain(|p| !folders.contains(p));
        } else {
            for folder in folders {
                if !pinned.contains(&folder) {
                    pinned.push(folder);
                }
            }
        }
        self.set_pinned(pinned);
    }

    /// Tira uma pasta do Quick access (o alfinete do painel).
    fn unpin(&mut self, path: &Path) {
        let mut pinned = self.pinned.clone();
        pinned.retain(|p| p != path);
        self.set_pinned(pinned);
    }

    /// Troca a lista e grava em `files.quick_access` no `settings.lua` (o `config.lua`
    /// vence: se ele define a lista, nada muda — decisão D15).
    fn set_pinned(&mut self, pinned: Vec<PathBuf>) {
        let config_path =
            clover_config::Config::default_path().unwrap_or_else(|| PathBuf::from("config.lua"));
        let fixed = settings::fixed_by_config(&config_path);
        if fixed.iter().any(|f| f == "files" || f == "files.quick_access") {
            self.message = Some("Quick access is set in config.lua".into());
            return;
        }
        let settings_path = settings::settings_path(&config_path);
        let mut values = settings::read_file(&settings_path);
        let list = pinned
            .iter()
            .map(|p| places::contract_home(p, &self.home))
            .collect();
        values.insert("files.quick_access".into(), SettingValue::List(list));
        if let Err(e) = settings::write_file(&settings_path, &values) {
            self.message = Some(format!("Cannot save Quick access: {e}"));
            return;
        }
        self.pinned = pinned;
        if self.current == places::quick_access() {
            self.reload();
        }
    }

    // ---------------------------------------------------------------------
    // Itens escolhidos
    // ---------------------------------------------------------------------

    /// Os nomes na ordem da lista.
    fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    fn index_of(&self, name: &str) -> Option<usize> {
        self.entries.iter().position(|e| e.name == name)
    }

    /// Os itens escolhidos, na ordem da lista.
    fn selected_entries(&self) -> Vec<Entry> {
        let entries = self.entries.iter();
        entries
            .filter(|e| self.selection.contains(&e.name))
            .cloned()
            .collect()
    }

    fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected_entries().into_iter().map(|e| e.path).collect()
    }

    /// O item principal da escolha (Enter, F2).
    fn main_index(&self) -> Option<usize> {
        self.selection.main().and_then(|name| self.index_of(name))
    }

    // ---------------------------------------------------------------------
    // Ações
    // ---------------------------------------------------------------------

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

    /// Outra janela do gerenciador, na mesma pasta.
    fn new_window(&mut self) {
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("clover-files"));
        if let Err(e) = std::process::Command::new(exe).arg(&self.current).spawn() {
            self.message = Some(format!("Cannot open a new window: {e}"));
        }
    }

    /// O terminal escolhido no config, já nesta pasta.
    fn open_terminal(&mut self) {
        let config = clover_config::Config::load();
        let terminal = clover_config::resolve_terminal(&config.general.terminal);
        let result = std::process::Command::new(&terminal)
            .current_dir(&self.current)
            .spawn();
        if let Err(e) = result {
            self.message = Some(format!("Cannot open {terminal}: {e}"));
        }
    }

    fn new_folder(&mut self) {
        if self.in_virtual() {
            return;
        }
        let name = unique_name(&self.current, "New folder");
        match std::fs::create_dir(self.current.join(&name)) {
            Ok(()) => {
                self.reload();
                // Já entra renomeando, como no Windows.
                if let Some(i) = self.index_of(&name) {
                    self.selection.set(&name);
                    self.renaming = Some((i, name, false));
                }
            }
            Err(e) => self.message = Some(format!("Cannot create the folder: {e}")),
        }
    }

    fn start_rename(&mut self) {
        if self.in_virtual() {
            return;
        }
        if let Some(i) = self.main_index() {
            self.renaming = Some((i, self.entries[i].name.clone(), false));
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
                self.selection.set(&new_name);
            }
            Err(e) => self.message = Some(format!("Cannot rename: {e}")),
        }
    }

    /// Delete: para a lixeira (dentro da lixeira, pergunta e apaga de vez).
    fn delete_selected(&mut self) {
        let names = self.selection.names_in(&self.names());
        if names.is_empty() || self.in_virtual() {
            return;
        }
        if self.in_trash() {
            self.confirm = Some(Confirm::DeleteForever(names));
            return;
        }
        self.move_to_trash(self.selected_paths());
    }

    fn move_to_trash(&mut self, paths: Vec<PathBuf>) {
        let trash = trash::trash_dir();
        for path in &paths {
            if let Err(e) = trash::move_to_trash(path, &trash) {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                self.message = Some(format!("Cannot delete {name}: {e}"));
                break;
            }
        }
        self.reload();
    }

    /// A resposta "Delete" da pergunta.
    fn confirmed(&mut self) {
        let trash = trash::trash_dir();
        let result = match self.confirm.take() {
            Some(Confirm::EmptyTrash) => trash::empty(&trash),
            Some(Confirm::DeleteForever(names)) => names
                .iter()
                .try_for_each(|name| trash::delete_forever(&trash, name)),
            None => Ok(()),
        };
        if let Err(e) = result {
            self.message = Some(format!("Cannot delete: {e}"));
        }
        self.reload();
    }

    /// Lixeira: devolve os itens escolhidos ao lugar de onde vieram.
    fn restore_selected(&mut self) {
        let trash = trash::trash_dir();
        let names = self.selection.names_in(&self.names());
        for name in &names {
            if let Err(e) = trash::restore(&trash, name) {
                self.message = Some(format!("Cannot restore {name}: {e}"));
                break;
            }
        }
        self.reload();
    }

    /// Ctrl+C / Ctrl+X: os caminhos vão para a área de transferência (os outros
    /// gerenciadores de arquivos também colam).
    fn copy(&mut self, ui: &mut Ui, cut: bool) {
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        let verb = if cut { "Cut" } else { "Copied" };
        self.message = Some(format!("{verb} {}", items_label(paths.len())));
        ui.copy_files(paths, cut);
    }

    /// Colar: pede os arquivos; eles chegam num quadro seguinte (`pasted`).
    fn paste(&mut self, ui: &mut Ui) {
        if self.in_trash() || self.in_virtual() {
            self.message = Some(format!("Cannot paste into {}", self.title()));
            return;
        }
        ui.request_paste_files();
    }

    /// Chegaram os arquivos colados: copia (ou move) para a pasta mostrada.
    fn pasted(&mut self, list: FileList) {
        let dest = self.current.clone();
        self.start_job(list.paths, dest, list.cut);
    }

    /// Copia ou move numa thread (a janela segue respondendo).
    fn start_job(&mut self, sources: Vec<PathBuf>, dest: PathBuf, cut: bool) {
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

    /// Soltou itens arrastados numa pasta: move (com Ctrl, copia). Na lixeira, apaga.
    fn dropped(&mut self, names: &[String], target: PathBuf, copy: bool) {
        let paths: Vec<PathBuf> = names
            .iter()
            .filter_map(|name| self.index_of(name))
            .map(|i| self.entries[i].path.clone())
            .collect();
        if target == trash::trash_dir().join("files") {
            self.move_to_trash(paths);
            return;
        }
        self.start_job(paths, target, !copy);
    }

    // ---------------------------------------------------------------------
    // Teclado
    // ---------------------------------------------------------------------

    fn keys(&mut self, ui: &mut Ui) {
        if self.renaming.is_some() {
            if ui.key_pressed(Key::Enter) {
                self.finish_rename();
            } else if ui.key_pressed(Key::Escape) {
                self.renaming = None;
            }
            return;
        }
        if self.editing_address {
            if ui.key_pressed(Key::Enter) {
                let dir = places::typed_place(&self.address, &self.home);
                self.editing_address = false;
                self.go(dir);
            } else if ui.key_pressed(Key::Escape) || !ui.typing() {
                // Esc ou clique fora: volta a mostrar o caminho em partes.
                self.editing_address = false;
            }
            return;
        }
        if ui.typing() {
            return;
        }
        if ui.key_pressed(Key::Enter)
            && let Some(i) = self.main_index()
        {
            self.open(i);
        }
        if ui.key_pressed(Key::Delete) {
            self.delete_selected();
        }
        if ui.key_pressed(Key::F2) {
            self.start_rename();
        }
        if ui.key_pressed(Key::Backspace) {
            self.go_up();
        }
        if ui.key_pressed(Key::Escape) {
            self.selection.clear();
            self.confirm = None;
        }
        self.ctrl_keys(ui);
    }

    /// Ctrl+C, Ctrl+X, Ctrl+V, Ctrl+A; abas: Ctrl+T, Ctrl+W; Ctrl+L: digitar o caminho.
    fn ctrl_keys(&mut self, ui: &mut Ui) {
        if ui.ctrl_pressed('t') {
            self.new_tab(self.current.clone());
        }
        if ui.ctrl_pressed('w') {
            self.close_tab(self.active_tab);
        }
        if ui.ctrl_pressed('l') {
            self.editing_address = true;
            self.address = self.address_text();
            ui.focus_text("address");
        }
        if ui.ctrl_pressed('c') {
            self.copy(ui, false);
        }
        if ui.ctrl_pressed('x') {
            self.copy(ui, true);
        }
        if ui.ctrl_pressed('v') {
            self.paste(ui);
        }
        if ui.ctrl_pressed('a') {
            self.selection.select_all(&self.names());
        }
    }
}

impl App for Files {
    fn title(&self) -> String {
        places::title_of(&self.current, &self.home, &trash::trash_dir().join("files"))
    }

    fn app_id(&self) -> String {
        "clover-files".into()
    }

    fn size(&self) -> (u32, u32) {
        (980, 620)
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
            // Os discos aparecem na tela This PC e no painel.
            if self.current == places::this_pc() {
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
        self.keys(ui);
        self.update_drag(ui);
        self.layout(ui);
        self.finish_drag(ui);
    }
}

/// A pasta pessoal (`$HOME`).
fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

fn main() {
    // Uma pasta dada (relativa à pasta atual, `~` aceito); sem nada, a opção `files.start`.
    let start = std::env::args().nth(1).map(|arg| {
        let path = places::expand_home(&arg, &home_dir());
        std::fs::canonicalize(&path).unwrap_or(path)
    });
    if let Err(e) = clover_ui::run(Files::new(start)) {
        eprintln!("clover-files: {e}");
        std::process::exit(1);
    }
}
