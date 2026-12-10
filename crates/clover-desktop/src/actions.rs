//! O que a área de trabalho faz com os arquivos: abrir, renomear, lixeira, colar,
//! soltar, desfazer, criar e os comandos dos menus. As operações de arquivo são as
//! do gerenciador de arquivos (`clover_files`), as mesmas do desfazer dele.

use std::path::{Path, PathBuf};

use clover_config::settings::{SettingValue, fixed_by_config, is_fixed, save_one};
use clover_files::ops::Job;
use clover_files::undo::{UndoStep, undo};
use clover_files::{listing, trash};
use clover_ui::{FileList, Ui};

use crate::app::{Desktop, PendingJob};
use crate::dialogs::Dialog;
use crate::grid::{Cell, IconSize};
use crate::items::{Item, Kind};
use crate::menus::{DesktopMenuState, Fixed};
use crate::positions::Spot;
use crate::rename::{self, Rename};

/// Roda um comando do usuário pelo `sh` (aspas, variáveis), sem esperar ele terminar.
/// Uma thread espera o fim (senão o processo ficaria "zumbi").
pub fn spawn_shell(command: &str) {
    match std::process::Command::new("sh").arg("-c").arg(command).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("clover-desktop: can't run {command}: {e}"),
    }
}

/// Roda um programa com argumentos (sem `sh`: um nome de arquivo com espaço ou aspas
/// chega inteiro).
pub fn spawn_program(program: &str, args: &[&str]) {
    match std::process::Command::new(program).args(args).spawn() {
        Ok(mut child) => {
            std::thread::spawn(move || child.wait());
        }
        Err(e) => eprintln!("clover-desktop: can't run {program}: {e}"),
    }
}

/// Um caminho entre aspas simples para o `sh`.
pub fn shell_quote(path: &Path) -> String {
    let text = path.to_string_lossy().replace('\'', r"'\''");
    format!("'{text}'")
}

/// Um nome que ainda não existe na pasta, mantendo a extensão no fim:
/// `New Text Document.txt`, `New Text Document (2).txt`...
pub fn unique_file_name(dir: &Path, stem: &str, extension: &str) -> String {
    let first = format!("{stem}{extension}");
    if !dir.join(&first).exists() {
        return first;
    }
    (2..)
        .map(|n| format!("{stem} ({n}){extension}"))
        .find(|name| !dir.join(name).exists())
        .unwrap_or(first)
}

impl Desktop {
    // -----------------------------------------------------------------
    // Abrir
    // -----------------------------------------------------------------

    /// Abre os escolhidos (duplo clique, Enter, Open).
    pub fn open_selected(&mut self) {
        for item in self.selected_items() {
            self.open_item(&item);
        }
    }

    /// Pasta e Trash no gerenciador de arquivos; atalho roda o app; arquivo no app
    /// padrão do tipo (`xdg-open`, como no gerenciador de arquivos).
    fn open_item(&self, item: &Item) {
        let file_manager = &self.config.general.file_manager;
        match &item.kind {
            Kind::Folder | Kind::Trash { .. } => {
                spawn_shell(&format!("{file_manager} {}", shell_quote(&item.path)));
            }
            Kind::App { exec, .. } => spawn_shell(&clover_apps::launch_command(exec)),
            Kind::File { .. } => {
                let path = item.path.to_string_lossy();
                spawn_program("xdg-open", &[&path]);
            }
        }
    }

    /// Properties: a caixa de propriedades do gerenciador de arquivos.
    fn open_properties(&self) {
        for path in self.selected_paths() {
            let path = path.to_string_lossy();
            spawn_program("clover-files", &["--properties", &path]);
        }
    }

    // -----------------------------------------------------------------
    // Renomear
    // -----------------------------------------------------------------

    /// F2: abre o campo no lugar do nome do ícone principal da seleção.
    pub fn start_rename(&mut self) {
        let Some(key) = self.selection.main().map(str::to_string) else {
            return;
        };
        let Some(item) = self.item(&key) else {
            return;
        };
        if item.is_trash() {
            return;
        }
        let is_dir = matches!(item.kind, Kind::Folder);
        self.rename = Some(Rename::start(&key, is_dir));
    }

    /// Enter (ou clique fora): renomeia. Nome repetido deixa o campo aberto com o aviso.
    pub fn finish_rename(&mut self) {
        let Some(mut current) = self.rename.take() else {
            return;
        };
        let new_name = current.new_name();
        match rename::check(&self.dir, &current.key, &new_name) {
            Ok(None) => {}
            Ok(Some(name)) => self.rename_file(&current.key, &name),
            Err(warning) => {
                current.error = Some(warning);
                self.rename = Some(current);
            }
        }
    }

    fn rename_file(&mut self, old: &str, new: &str) {
        let (from, to) = (self.dir.join(old), self.dir.join(new));
        if let Err(e) = std::fs::rename(&from, &to) {
            self.dialog = Some(Dialog::Message(format!("Can't rename {old}: {e}")));
            return;
        }
        // O ícone fica no mesmo lugar com o nome novo.
        if let Some(spot) = self.positions.remove(old) {
            self.positions.insert(new.to_string(), spot);
        }
        self.undo.push(UndoStep::Renamed { from, to });
        self.selection.set(new);
        self.reload();
    }

    // -----------------------------------------------------------------
    // Lixeira e apagar
    // -----------------------------------------------------------------

    pub fn move_to_trash(&mut self, paths: &[PathBuf]) {
        let mut names = Vec::new();
        for path in paths {
            match trash::move_to_trash(path, &self.trash) {
                Ok(name) => names.push(name),
                Err(e) => {
                    self.dialog = Some(Dialog::Message(format!("Can't delete {}: {e}", path.display())));
                    break;
                }
            }
        }
        if !names.is_empty() {
            self.undo.push(UndoStep::Trashed(names));
        }
        self.reload();
    }

    /// Shift+Delete confirmado: apaga de vez (não se desfaz).
    pub fn delete_forever(&mut self, paths: &[PathBuf]) {
        for path in paths {
            if let Err(e) = clover_files::ops::remove_tree(path) {
                self.dialog = Some(Dialog::Message(format!("Can't delete {}: {e}", path.display())));
                break;
            }
        }
        self.reload();
    }

    pub fn empty_trash(&mut self) {
        if let Err(e) = trash::empty(&self.trash) {
            self.dialog = Some(Dialog::Message(format!("Can't empty the Trash: {e}")));
        }
        self.reload();
    }

    // -----------------------------------------------------------------
    // Área de transferência, soltar e colar
    // -----------------------------------------------------------------

    /// Ctrl+C (`cut = false`) e Ctrl+X: o mesmo formato do gerenciador de arquivos.
    pub fn copy_selected(&mut self, ui: &mut Ui, cut: bool) {
        let paths = self.selected_paths();
        if paths.is_empty() {
            return;
        }
        self.cut = if cut { paths.clone() } else { Vec::new() };
        ui.copy_files(paths, cut);
    }

    /// Arquivos que chegaram neste quadro: colados (Ctrl+V) ou soltos (arrastar).
    pub fn receive_files(&mut self, ui: &mut Ui) {
        if let Some(list) = ui.input().pasted_files.clone() {
            self.cut.clear();
            self.start_job(list.paths, self.dir.clone(), list.cut, None);
        }
        if let Some((list, at)) = ui.input().dropped_files.clone() {
            self.dropped(list, at);
        }
    }

    /// Soltaram arquivos em `at`: em cima de uma pasta ou do Trash, vão para lá; no
    /// vazio, se vieram da própria área de trabalho, os ícones mudam de lugar; se
    /// vieram de outro app, são copiados para a pasta Desktop.
    fn dropped(&mut self, list: FileList, at: (f32, f32)) {
        let own = self.drag.take().filter(|drag| drag.paths == list.paths);
        let dragged_keys = own.as_ref().map(|d| d.keys.clone()).unwrap_or_default();
        let places = self.places();
        let target = crate::mouse::icon_at(&places, at)
            .filter(|key| !dragged_keys.contains(key))
            .and_then(|key| self.item(&key).cloned())
            .filter(Item::accepts_drop);
        match (target, own) {
            (Some(target), _) if target.is_trash() => self.move_to_trash(&list.paths),
            (Some(folder), own) => self.start_job(list.paths, folder.path, own.is_some(), None),
            (None, Some(drag)) => self.move_icons(&drag.keys, (at.0 - drag.start.0, at.1 - drag.start.1)),
            (None, None) => self.start_job(list.paths, self.dir.clone(), false, Some(at)),
        }
    }

    /// Arrastou ícones para outro lugar da área de trabalho: cada um anda a mesma
    /// distância; alinhado à grade, vai para a célula livre mais perto.
    fn move_icons(&mut self, keys: &[String], delta: (f32, f32)) {
        if self.config.desktop.auto_arrange {
            // Com "Auto arrange", os ícones voltam à ordem.
            return;
        }
        let places = self.places();
        let mut occupied = std::collections::HashSet::new();
        for (item, spot) in self.items.iter().zip(&self.spots) {
            if let (Spot::Cell(cell), false) = (spot, keys.contains(&item.key)) {
                occupied.insert(*cell);
            }
        }
        for (key, rect) in places.iter().filter(|(key, _)| keys.contains(key)) {
            let (x, y) = (rect.x + delta.0, rect.y + delta.1);
            let spot = if self.config.desktop.align_to_grid {
                let center = (x + rect.w / 2.0, y + rect.h / 2.0);
                let cell = self.grid.nearest_free(center, &occupied);
                occupied.insert(cell);
                Spot::Cell(cell)
            } else {
                Spot::Point(x, y)
            };
            self.positions.insert(key.clone(), spot);
        }
        self.layout();
    }

    /// Copia (ou move) para `dest` numa thread. `at`: onde pôr os ícones novos.
    pub fn start_job(&mut self, paths: Vec<PathBuf>, dest: PathBuf, cut: bool, at: Option<(f32, f32)>) {
        if paths.is_empty() {
            return;
        }
        let waker = self.waker.clone();
        let job = Job::start(paths, dest, cut, move || {
            if let Some(waker) = &waker {
                waker.wake();
            }
        });
        self.jobs.push(PendingJob { job, at });
    }

    /// Os trabalhos que terminaram: guarda o desfazer e põe os ícones no lugar.
    pub fn finish_jobs(&mut self) {
        let mut index = 0;
        while index < self.jobs.len() {
            let Some(result) = self.jobs[index].job.finished() else {
                index += 1;
                continue;
            };
            let pending = self.jobs.remove(index);
            if let Some(error) = result.error {
                self.dialog = Some(Dialog::Message(error));
            }
            if result.done.is_empty() {
                continue;
            }
            if let Some(at) = pending.at {
                self.place_new_at(&result.done, at);
            }
            let step = if result.moved {
                UndoStep::Moved(result.done)
            } else {
                UndoStep::Copied(result.done)
            };
            self.undo.push(step);
            self.reload();
            self.changed = true;
        }
    }

    /// Os ícones novos (soltos de outro app) nas células livres perto de `at`.
    fn place_new_at(&mut self, done: &[(PathBuf, PathBuf)], at: (f32, f32)) {
        let mut occupied: std::collections::HashSet<Cell> = self
            .spots
            .iter()
            .filter_map(|spot| match spot {
                Spot::Cell(cell) => Some(*cell),
                Spot::Point(..) => None,
            })
            .collect();
        for (_, target) in done {
            if target.parent() != Some(self.dir.as_path()) {
                continue;
            }
            let Some(name) = target.file_name() else {
                continue;
            };
            let cell = self.grid.nearest_free(at, &occupied);
            occupied.insert(cell);
            self.positions
                .insert(name.to_string_lossy().into_owned(), Spot::Cell(cell));
        }
    }

    /// Ctrl+Z: desfaz a última operação.
    pub fn undo_last(&mut self) {
        let Some(step) = self.undo.pop() else {
            return;
        };
        if let Err(e) = undo(&step, &self.trash) {
            self.dialog = Some(Dialog::Message(e));
        }
        self.reload();
    }

    // -----------------------------------------------------------------
    // New
    // -----------------------------------------------------------------

    /// New > Folder: cria "New folder" onde o menu abriu e já abre o renomear.
    fn new_folder(&mut self) {
        let name = listing::unique_name(&self.dir, "New folder");
        let path = self.dir.join(&name);
        if let Err(e) = std::fs::create_dir(&path) {
            self.dialog = Some(Dialog::Message(format!("Can't create the folder: {e}")));
            return;
        }
        self.undo.push(UndoStep::CreatedFolder(path));
        self.after_new(&name, true);
    }

    /// New > Text Document: um arquivo vazio "New Text Document.txt".
    fn new_text_document(&mut self) {
        let name = unique_file_name(&self.dir, "New Text Document", ".txt");
        if let Err(e) = std::fs::write(self.dir.join(&name), "") {
            self.dialog = Some(Dialog::Message(format!("Can't create the file: {e}")));
            return;
        }
        self.after_new(&name, false);
    }

    /// O ícone novo vai para perto de onde o menu abriu, escolhido e renomeando.
    fn after_new(&mut self, name: &str, is_dir: bool) {
        let occupied = self
            .spots
            .iter()
            .filter_map(|spot| match spot {
                Spot::Cell(cell) => Some(*cell),
                Spot::Point(..) => None,
            })
            .collect();
        let cell = self.grid.nearest_free(self.menu_at, &occupied);
        self.positions.insert(name.to_string(), Spot::Cell(cell));
        self.reload();
        self.selection.set(name);
        self.rename = Some(Rename::start(name, is_dir));
    }

    // -----------------------------------------------------------------
    // Opções (View e Sort by) no settings.lua
    // -----------------------------------------------------------------

    /// Grava uma opção `desktop.<nome>` no `settings.lua` e relê.
    fn save_option(&mut self, name: &str, value: SettingValue) {
        let Some(config) = self.config_path.clone() else {
            return;
        };
        if let Err(e) = save_one(&config, &format!("desktop.{name}"), value) {
            self.dialog = Some(Dialog::Message(format!("Can't save the setting: {e}")));
        }
        self.reload_config();
    }

    /// As opções fixadas pelo usuário no `config.lua`.
    fn fixed(&self) -> Fixed {
        let Some(config) = &self.config_path else {
            return Fixed::default();
        };
        let fixed = fixed_by_config(config);
        let check = |name: &str| is_fixed(&fixed, &format!("desktop.{name}"));
        Fixed {
            icon_size: check("icon_size"),
            auto_arrange: check("auto_arrange"),
            align_to_grid: check("align_to_grid"),
            show_icons: check("show_icons"),
            sort_by: check("sort_by"),
        }
    }

    /// O que o menu da área de trabalho mostra agora.
    pub fn menu_state(&self) -> DesktopMenuState {
        let desktop = &self.config.desktop;
        DesktopMenuState {
            icon_size: self.icon_size(),
            auto_arrange: desktop.auto_arrange,
            align_to_grid: desktop.align_to_grid,
            show_icons: desktop.show_icons,
            undo_label: self.undo.last().map(|step| step.label().to_string()),
            // O Wayland só diz o que há na área de transferência ao colar: Paste fica
            // sempre ligado (sem arquivos, não acontece nada).
            can_paste: true,
            fixed: self.fixed(),
        }
    }

    /// Sort by: os ícones voltam para a grade nessa ordem (os lugares são esquecidos).
    fn sort_by(&mut self, value: &str) {
        self.positions.clear();
        self.save_option("sort_by", SettingValue::Text(value.into()));
        self.layout();
    }

    // -----------------------------------------------------------------
    // Os comandos dos menus
    // -----------------------------------------------------------------

    pub fn command(&mut self, ui: &mut Ui, id: &str) {
        let desktop = self.config.desktop.clone();
        match id {
            "view.large" | "view.medium" | "view.small" => {
                let size = IconSize::from_name(id.trim_start_matches("view."));
                self.save_option("icon_size", SettingValue::Text(size.name().into()));
            }
            "view.auto_arrange" => {
                self.save_option("auto_arrange", SettingValue::Bool(!desktop.auto_arrange))
            }
            "view.align_to_grid" => {
                self.save_option("align_to_grid", SettingValue::Bool(!desktop.align_to_grid))
            }
            "view.show_icons" => self.save_option("show_icons", SettingValue::Bool(!desktop.show_icons)),
            "sort.name" => self.sort_by("name"),
            "sort.size" => self.sort_by("size"),
            "sort.type" => self.sort_by("type"),
            "sort.modified" => self.sort_by("modified"),
            "desktop.refresh" => self.reload(),
            "edit.paste" => ui.request_paste_files(),
            "edit.undo" => self.undo_last(),
            "new.folder" => self.new_folder(),
            "new.text" => self.new_text_document(),
            "open.display" => spawn_program("clover-settings", &["display"]),
            "open.personalize" => spawn_program("clover-settings", &["background"]),
            _ => self.item_command(ui, id),
        }
    }

    /// Os comandos do menu de um ícone e do Trash.
    fn item_command(&mut self, ui: &mut Ui, id: &str) {
        match id {
            "item.open" => self.open_selected(),
            "item.open_with" => {
                if let Some(path) = self.selected_paths().first() {
                    self.dialog = Some(Dialog::open_with(path.clone()));
                }
            }
            "item.cut" => self.copy_selected(ui, true),
            "item.copy" => self.copy_selected(ui, false),
            "item.delete" => {
                let paths = self.selected_paths();
                self.move_to_trash(&paths);
            }
            "item.rename" => self.start_rename(),
            "item.properties" => self.open_properties(),
            "trash.empty" => self.dialog = Some(Dialog::EmptyTrash),
            other => eprintln!("clover-desktop: unknown command {other}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nome_novo_mantem_a_extensao() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(
            unique_file_name(dir.path(), "New Text Document", ".txt"),
            "New Text Document.txt"
        );
        std::fs::write(dir.path().join("New Text Document.txt"), "").unwrap();
        assert_eq!(
            unique_file_name(dir.path(), "New Text Document", ".txt"),
            "New Text Document (2).txt"
        );
    }

    #[test]
    fn aspas_para_o_sh() {
        assert_eq!(shell_quote(Path::new("/a b/it's")), r"'/a b/it'\''s'");
    }
}
