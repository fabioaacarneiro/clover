//! Gerenciador de arquivos do olwm, no estilo do Explorador do Windows 10 escuro:
//! faixa de opções (File, Home, View), barra com voltar/avançar/subir, o caminho e a
//! busca, o painel de navegação à esquerda e a lista em detalhes (nome, data, tipo,
//! tamanho) ou em ícones grandes com miniaturas. Ícones do tema (Win11-dark).
//!
//! Uso: `olwm-files [pasta]` (sem pasta: a pasta pessoal).
//!
//! Partes:
//! - `main.rs`: o estado e as ações (abrir, renomear, copiar, colar, lixeira);
//! - `view.rs`: o desenho (faixa de opções, endereço, painel, lista, arrastar);
//! - `kinds.rs`: qual ícone cada item usa; `icons.rs`: os ícones do tema;
//! - `listing.rs`: ler pastas; `selection.rs`: os itens escolhidos;
//! - `ops.rs`: copiar e mover (numa thread); `trash.rs`: a lixeira;
//! - `thumbs.rs`: miniaturas das fotos (numa thread).

mod icons;
mod kinds;
mod listing;
mod ops;
mod selection;
mod thumbs;
mod trash;
mod view;

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use olwm_ui::{App, FileList, Key, Ui, Waker};

use icons::Icons;
use listing::{Entry, read_dir, unique_name};
use ops::{Job, items_label};
use selection::Selection;
use thumbs::Thumbnails;

/// Lista em detalhes ou ícones grandes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ViewMode {
    Details,
    Icons,
}

/// As abas da faixa de opções.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RibbonTab {
    File,
    Home,
    View,
}

impl RibbonTab {
    fn label(self) -> &'static str {
        match self {
            RibbonTab::File => "File",
            RibbonTab::Home => "Home",
            RibbonTab::View => "View",
        }
    }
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
    current: PathBuf,
    /// Pastas visitadas (para voltar) e as de onde se voltou (para avançar).
    back: Vec<PathBuf>,
    forward: Vec<PathBuf>,
    entries: Vec<Entry>,
    selection: Selection,
    show_hidden: bool,
    view: ViewMode,
    ribbon_tab: RibbonTab,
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
    waker: Option<Waker>,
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
            selection: Selection::default(),
            show_hidden: false,
            view: ViewMode::Details,
            ribbon_tab: RibbonTab::Home,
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
            icons: Icons::new(olwm_config::Config::load().theme.icon_theme),
            trash_full: false,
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
        // Outra pasta: a busca começa vazia.
        if dir != self.current {
            self.filter.clear();
        }
        match read_dir(&dir, self.show_hidden) {
            Ok(mut entries) => {
                let filter = self.filter.trim().to_lowercase();
                entries.retain(|e| filter.is_empty() || e.name.to_lowercase().contains(&filter));
                self.entries = entries;
                self.current = dir;
                self.message = None;
            }
            Err(e) => self.message = Some(format!("Cannot open {}: {e}", dir.display())),
        }
        self.address = self.current.display().to_string();
        self.editing_address = false;
        self.trash_full =
            std::fs::read_dir(trash::trash_dir().join("files")).is_ok_and(|mut items| items.next().is_some());
        self.selection.clear();
        self.renaming = None;
        self.confirm = None;
        self.load_origins();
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
        if let Some(parent) = self.current.parent().map(Path::to_path_buf) {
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
        let exe = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("olwm-files"));
        if let Err(e) = std::process::Command::new(exe).arg(&self.current).spawn() {
            self.message = Some(format!("Cannot open a new window: {e}"));
        }
    }

    /// O terminal escolhido no config, já nesta pasta.
    fn open_terminal(&mut self) {
        let config = olwm_config::Config::load();
        let terminal = olwm_config::resolve_terminal(&config.general.terminal);
        let result = std::process::Command::new(&terminal)
            .current_dir(&self.current)
            .spawn();
        if let Err(e) = result {
            self.message = Some(format!("Cannot open {terminal}: {e}"));
        }
    }

    fn new_folder(&mut self) {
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
        if names.is_empty() {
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
        if self.in_trash() {
            self.message = Some("Cannot paste into the Trash".into());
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
                let dir = PathBuf::from(self.address.trim());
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

    /// Ctrl+C, Ctrl+X, Ctrl+V e Ctrl+A.
    fn ctrl_keys(&mut self, ui: &mut Ui) {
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
        if self.in_trash() {
            return "Trash".into();
        }
        if self.current == self.home {
            return "Home".into();
        }
        if self.current == Path::new("/") {
            return "File system".into();
        }
        let name = self.current.file_name().map(|n| n.to_string_lossy().to_string());
        name.unwrap_or_else(|| self.current.display().to_string())
    }

    fn app_id(&self) -> String {
        "olwm-files".into()
    }

    fn size(&self) -> (u32, u32) {
        (980, 620)
    }

    fn set_waker(&mut self, waker: Waker) {
        self.thumbs.start(waker.clone());
        self.waker = Some(waker);
    }

    /// Miniaturas prontas e cópias terminadas pedem desenho.
    fn tick(&mut self) -> bool {
        let mut changed = self.thumbs.collect();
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
