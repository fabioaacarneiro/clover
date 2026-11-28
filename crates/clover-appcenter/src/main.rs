//! Central de apps do clover: procura apps no catálogo da distro (AppStream: nome,
//! ícone, resumo, descrição, categorias) e nos pacotes (apt, dnf, pacman, zypper), e
//! instala/remove/atualiza sem terminal pelo `pkexec`: a senha é pedida na janela do
//! agente do polkit do clover e o andamento aparece aqui (decisão D22). Sem `pkexec`, o
//! jeito antigo: o terminal com o comando `sudo` à vista (D16).
//!
//! Partes: `main.rs` (a tela), `appstream.rs` (o catálogo), `packages.rs` (o
//! gerenciador de pacotes), `job.rs` (o comando rodando). Buscar é lento: roda numa
//! thread e volta por um canal.

mod appstream;
mod job;
mod packages;

use std::collections::HashMap;
use std::sync::mpsc::{Receiver, channel};

use clover_config::Config;
use clover_draw::Pixmap;
use clover_ui::{App, Key, Rect, Ui};

use appstream::{CATEGORIES, Component};
use job::Job;
use packages::{Action, Manager, Package, detect};

/// Altura de uma linha da lista de apps e tamanho do ícone nela.
const ROW_H: f32 = 56.0;
const ROW_ICON: f32 = 32.0;
const DETAIL_ICON: f32 = 64.0;

/// Uma linha da lista: um app do catálogo ou um pacote que não está nele.
#[derive(Clone, Debug, PartialEq)]
struct Item {
    name: String,
    summary: String,
    package: String,
    installed: bool,
    /// O app no catálogo (para abrir os detalhes).
    component: Option<String>,
    icon: Option<String>,
}

impl Item {
    fn from_component(c: Component, installed: &[String]) -> Item {
        Item {
            installed: installed.contains(&c.package),
            name: c.name,
            summary: c.summary,
            package: c.package,
            component: Some(c.id),
            icon: c.icon,
        }
    }

    fn from_package(p: Package) -> Item {
        Item {
            name: p.name.clone(),
            summary: p.summary,
            package: p.name,
            installed: p.installed,
            component: None,
            icon: None,
        }
    }
}

/// Junta os apps do catálogo e os pacotes encontrados (sem repetir o pacote de um
/// app). Os apps vêm primeiro: é o que a pessoa procura numa loja.
fn merge(apps: Vec<Component>, packages: Vec<Package>, installed: &[String]) -> Vec<Item> {
    let mut items: Vec<Item> = apps
        .into_iter()
        .map(|c| Item::from_component(c, installed))
        .collect();
    for package in packages {
        if !items.iter().any(|i| i.package == package.name) {
            items.push(Item::from_package(package));
        }
    }
    items
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Page {
    Search,
    Categories,
    Updates,
}

const PAGES: [(Page, &str); 3] = [
    (Page::Search, "Search"),
    (Page::Categories, "Categories"),
    (Page::Updates, "Updates"),
];

struct AppCenter {
    manager: Option<Manager>,
    page: Page,
    query: String,
    /// A lista mostrada (resultado da busca ou da categoria).
    items: Vec<Item>,
    /// Busca ou categoria rodando em segundo plano (a janela não trava).
    pending: Option<Receiver<Vec<Item>>>,
    /// A categoria aberta (índice em `CATEGORIES`).
    category: Option<usize>,
    /// O app aberto nos detalhes, e o pedido dele em andamento.
    details: Option<(Item, Component)>,
    pending_details: Option<(Item, Receiver<Option<Component>>)>,
    /// Ícones já lidos, pelo nome no catálogo (`None` = não existe).
    icons: HashMap<(String, u32), Option<Pixmap>>,
    status: String,
    /// O resultado do último Install/Remove (mostrado nos detalhes).
    action_message: Option<String>,
    /// Instalar/remover/atualizar em andamento.
    job: Option<Job>,
    /// O último pedido (para o "Run in terminal instead" quando falha).
    last_action: Option<(Action, String)>,
    job_failed: bool,
}

impl AppCenter {
    fn new() -> Self {
        let manager = detect();
        let status = match manager {
            Some(m) => format!("Package manager: {}", m.name()),
            None => "No supported package manager found (apt, dnf, pacman, zypper).".into(),
        };
        AppCenter {
            manager,
            page: Page::Search,
            query: String::new(),
            items: Vec::new(),
            pending: None,
            category: None,
            details: None,
            pending_details: None,
            icons: HashMap::new(),
            status,
            action_message: None,
            job: None,
            last_action: None,
            job_failed: false,
        }
    }

    /// Busca no catálogo e nos pacotes, numa thread.
    fn search(&mut self) {
        let Some(manager) = self.manager else { return };
        let query = self.query.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.status = format!("Searching for \u{201c}{query}\u{201d}...");
        self.details = None;
        self.start(move || {
            let installed = manager.installed_names();
            let apps = if appstream::available() {
                appstream::search(&query)
            } else {
                Vec::new()
            };
            merge(apps, manager.search(&query), &installed)
        });
    }

    /// Os apps de uma categoria, numa thread.
    fn open_category(&mut self, index: usize) {
        let Some(manager) = self.manager else { return };
        let (label, name) = CATEGORIES[index];
        self.category = Some(index);
        self.details = None;
        self.items.clear();
        self.status = format!("Loading {label}...");
        self.start(move || {
            let installed = manager.installed_names();
            merge(appstream::category(name), Vec::new(), &installed)
        });
    }

    /// Roda `work` numa thread; o resultado chega no `tick`.
    fn start(&mut self, work: impl FnOnce() -> Vec<Item> + Send + 'static) {
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let _ = sender.send(work());
        });
        self.pending = Some(receiver);
    }

    /// Abre os detalhes de um app (descrição e categorias vêm do catálogo).
    fn open_details(&mut self, item: Item) {
        let Some(id) = item.component.clone() else { return };
        self.action_message = None;
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let _ = sender.send(appstream::details(&id));
        });
        self.pending_details = Some((item, receiver));
    }

    /// Instala, remove ou atualiza: pelo `pkexec`, sem terminal (D22); sem `pkexec`,
    /// no terminal. No modo de teste, só anota o comando num arquivo.
    fn run(&mut self, action: Action, name: &str) {
        let Some(manager) = self.manager else { return };
        if self.job.is_some() {
            self.status = "Wait for the current task to finish.".into();
            return;
        }
        self.last_action = Some((action, name.to_string()));
        self.job_failed = false;
        let label = match action {
            Action::Install => format!("Installing {name}"),
            Action::Remove => format!("Removing {name}"),
            Action::Upgrade => "Updating all apps".to_string(),
        };
        let command = if manager == Manager::Fake {
            let log = std::env::var("HOME").unwrap_or_default() + "/appcenter.log";
            let line = format!("{} >> '{log}'", manager.command(action, name));
            vec!["sh".to_string(), "-c".to_string(), line]
        } else if packages::installed("pkexec") {
            let mut command = vec!["pkexec".to_string()];
            command.extend(manager.root_command(action, name));
            command
        } else {
            self.run_in_terminal(action, name);
            return;
        };
        self.status = format!("{label}...");
        self.action_message = Some(self.status.clone());
        self.job = Some(Job::start(label, command));
    }

    /// O jeito antigo (D16): o terminal com o comando `sudo` à vista.
    fn run_in_terminal(&mut self, action: Action, name: &str) {
        let Some(manager) = self.manager else { return };
        let command = manager.command(action, name);
        let config = Config::load();
        let terminal = clover_config::resolve_terminal(&config.general.terminal);
        let wait = format!("{command}; echo; echo 'Press Enter to close'; read _");
        let args = clover_config::terminal_command(&terminal, &wait);
        let result = std::process::Command::new(&args[0]).args(&args[1..]).spawn();
        self.status = match result {
            Ok(_) => format!("Running in the terminal: {command}"),
            Err(e) => format!("Cannot run {command}: {e}"),
        };
        self.action_message = Some(self.status.clone());
    }

    /// O comando em andamento: mostra a última linha e, no fim, o resultado.
    fn poll_job(&mut self) -> bool {
        let Some(job) = self.job.as_mut() else {
            return false;
        };
        let (changed, done) = job.poll();
        let label = job.label.clone();
        if changed {
            self.status = format!("{label}... {}", job.last_line);
        }
        if let Some(result) = done {
            self.job = None;
            self.job_failed = result.is_err();
            self.status = match &result {
                Ok(()) => format!("{label}: done."),
                Err(e) => format!("{label}: {e}"),
            };
            if result.is_ok() {
                self.mark_installed();
            }
        }
        if changed {
            self.action_message = Some(self.status.clone());
        }
        changed
    }

    /// Deu certo: os botões passam a mostrar "Remove" (ou "Install").
    fn mark_installed(&mut self) {
        let Some((action, name)) = self.last_action.clone() else {
            return;
        };
        let installed = match action {
            Action::Install => true,
            Action::Remove => false,
            Action::Upgrade => return,
        };
        for item in self.items.iter_mut().filter(|i| i.package == name) {
            item.installed = installed;
        }
        if let Some((item, _)) = self.details.as_mut()
            && item.package == name
        {
            item.installed = installed;
        }
    }

    /// Instalar ou remover, conforme o app já esteja instalado.
    fn install_or_remove(&mut self, item: &Item) {
        let action = if item.installed {
            Action::Remove
        } else {
            Action::Install
        };
        self.run(action, &item.package);
    }

    /// O ícone de um app no tamanho `size` (pontos), lido uma vez só.
    fn icon(&mut self, ui: &Ui, name: &str, size: f32) -> Option<&Pixmap> {
        let px = (size * ui.scale() as f32).round() as u32;
        let key = (name.to_string(), px);
        if !self.icons.contains_key(&key) {
            let path = appstream::icon_path(name);
            let pixmap = path.and_then(|p| clover_draw::image::load_icon(&p, px));
            self.icons.insert(key.clone(), pixmap);
        }
        self.icons.get(&key).and_then(Option::as_ref)
    }

    // ---------------------------------------------------------------------
    // Páginas
    // ---------------------------------------------------------------------

    fn search_page(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            ui.text_input("query", &mut self.query, "Search apps (for example: gimp)");
            if ui.accent_button("Search").clicked {
                self.search();
            }
        });
        if ui.key_pressed(Key::Enter) {
            self.search();
        }
        ui.label_dim(&self.status.clone());
        self.terminal_fallback(ui);
        self.item_list(ui);
    }

    fn categories_page(&mut self, ui: &mut Ui) {
        if let Some(index) = self.category {
            if ui.button("\u{2190} All categories").clicked {
                self.category = None;
                self.items.clear();
                return;
            }
            ui.subheading(CATEGORIES[index].0);
            ui.label_dim(&self.status.clone());
            self.item_list(ui);
            return;
        }
        for (index, (label, _)) in CATEGORIES.iter().enumerate() {
            if ui.list_item(label, false).clicked {
                self.open_category(index);
            }
        }
    }

    fn updates_page(&mut self, ui: &mut Ui) {
        ui.label("Update every installed app and the system.");
        if ui.accent_button("Update everything").clicked {
            self.run(Action::Upgrade, "");
        }
        ui.label_dim(&self.status.clone());
    }

    /// A lista de apps: ícone, nome, resumo e o botão Install/Remove à direita.
    /// Clicar no resto da linha abre os detalhes.
    fn item_list(&mut self, ui: &mut Ui) {
        let mut install = None;
        let mut open = None;
        let items = self.items.clone();
        ui.scroll_area("results", 0.0, |ui| {
            for item in &items {
                match self.item_row(ui, item) {
                    RowClick::Button => install = Some(item.clone()),
                    RowClick::Row => open = Some(item.clone()),
                    RowClick::None => {}
                }
            }
        });
        if let Some(item) = install {
            self.install_or_remove(&item);
        }
        if let Some(item) = open {
            self.open_details(item);
        }
    }

    fn item_row(&mut self, ui: &mut Ui, item: &Item) -> RowClick {
        let r = ui.allocate(0.0, ROW_H);
        let resp = ui.interact(clover_ui::widgets::id_from(&item.package), r);
        let c = ui.theme().colors.clone();
        if resp.hovered && item.component.is_some() {
            ui.fill(r, c.control);
        }
        self.draw_icon(ui, item, r.x + 8.0, r.y + (ROW_H - ROW_ICON) / 2.0, ROW_ICON);
        let text_x = r.x + 16.0 + ROW_ICON;
        let text_w = r.w - (text_x - r.x) - 130.0;
        ui.draw_text(&item.name, text_x, r.y + 8.0, 15.0, c.window_text, Some(text_w));
        ui.draw_text(&item.summary, text_x, r.y + 30.0, 13.0, c.text_dim, Some(text_w));
        // O botão encostado à direita, por cima da linha (sem ocupar espaço no layout);
        // a largura dele é a do texto mais as margens do `ui.button`.
        let label = if item.installed { "Remove" } else { "Install" };
        let button_w = ui.measure(label, 14.0).0 + 32.0;
        let saved = ui.cursor();
        ui.set_cursor(r.x + r.w - button_w - 12.0, r.y + (ROW_H - 32.0) / 2.0);
        let button = ui.button(label);
        ui.set_cursor(saved.0, saved.1);
        if button.clicked {
            RowClick::Button
        } else if resp.clicked && !button.hovered && item.component.is_some() {
            RowClick::Row
        } else {
            RowClick::None
        }
    }

    /// O ícone do catálogo ou, sem ele, um quadrado com a inicial (como no menu Iniciar).
    fn draw_icon(&mut self, ui: &mut Ui, item: &Item, x: f32, y: f32, size: f32) {
        if let Some(name) = item.icon.clone()
            && let Some(pixmap) = self.icon(ui, &name, size).cloned()
        {
            ui.draw_image(&pixmap, x, y);
            return;
        }
        let c = ui.theme().colors.clone();
        let square = Rect::new(x, y, size, size);
        ui.fill(square, c.accent);
        let letter: String = item.name.chars().take(1).flat_map(char::to_uppercase).collect();
        let (w, h) = ui.measure(&letter, size * 0.5);
        ui.draw_text(
            &letter,
            x + (size - w) / 2.0,
            y + (size - h) / 2.0,
            size * 0.5,
            c.window_text,
            None,
        );
    }

    /// Os detalhes de um app: ícone grande, nome, resumo, botão, descrição.
    fn details_page(&mut self, ui: &mut Ui) {
        let Some((item, component)) = self.details.clone() else {
            return;
        };
        if ui.button("\u{2190} Back").clicked {
            self.details = None;
            return;
        }
        ui.space(8.0);
        let top = ui.allocate(0.0, DETAIL_ICON);
        self.draw_icon(ui, &item, top.x, top.y, DETAIL_ICON);
        let c = ui.theme().colors.clone();
        let text_x = top.x + DETAIL_ICON + 16.0;
        ui.draw_text(&component.name, text_x, top.y + 6.0, 24.0, c.window_text, None);
        ui.draw_text(&component.summary, text_x, top.y + 40.0, 14.0, c.text_dim, None);
        ui.space(12.0);
        let label = if item.installed { "Remove" } else { "Install" };
        if ui.accent_button(label).clicked {
            self.install_or_remove(&item);
        }
        if let Some(message) = self.action_message.clone() {
            ui.label_dim(&message);
        }
        self.terminal_fallback(ui);
        ui.space(8.0);
        ui.scroll_area("details", 0.0, |ui| {
            ui.paragraph(&component.description);
            ui.space(12.0);
            if !component.categories.is_empty() {
                ui.label_dim(&format!("Categories: {}", component.categories.join(", ")));
            }
            ui.label_dim(&format!("Package: {}", component.package));
        });
    }
}

impl AppCenter {
    /// Depois de uma falha: o mesmo pedido pelo terminal (com `sudo`).
    fn terminal_fallback(&mut self, ui: &mut Ui) {
        if !self.job_failed {
            return;
        }
        if ui.button("Run in terminal instead").clicked
            && let Some((action, name)) = self.last_action.clone()
        {
            self.job_failed = false;
            self.run_in_terminal(action, &name);
        }
    }
}

/// O que um clique numa linha da lista fez.
enum RowClick {
    None,
    /// O botão Install/Remove.
    Button,
    /// O resto da linha (abrir os detalhes).
    Row,
}

impl App for AppCenter {
    fn title(&self) -> String {
        "App Center".into()
    }

    fn app_id(&self) -> String {
        "clover-appcenter".into()
    }

    fn tick(&mut self) -> bool {
        let mut changed = self.poll_job();
        if let Some(receiver) = &self.pending
            && let Ok(items) = receiver.try_recv()
        {
            self.status = format!("{} results", items.len());
            self.items = items;
            self.pending = None;
            changed = true;
        }
        if let Some((item, receiver)) = &self.pending_details
            && let Ok(found) = receiver.try_recv()
        {
            // Sem detalhes no catálogo: os detalhes mostram o que a lista já tinha.
            let component = found.unwrap_or_else(|| Component {
                name: item.name.clone(),
                summary: item.summary.clone(),
                package: item.package.clone(),
                ..Component::default()
            });
            self.details = Some((item.clone(), component));
            self.pending_details = None;
            changed = true;
        }
        changed
    }

    fn ui(&mut self, ui: &mut Ui) {
        let menu_bg = ui.theme().colors.menu;
        ui.sidebar(220.0, menu_bg, |ui| {
            ui.padding(12.0);
            ui.subheading("App Center");
            ui.space(8.0);
            for (page, label) in PAGES {
                if ui.nav_item(label, self.page == page).clicked {
                    self.page = page;
                    self.details = None;
                }
            }
        });
        ui.padding(24.0);
        if self.details.is_some() {
            self.details_page(ui);
            return;
        }
        let heading = PAGES
            .iter()
            .find(|(p, _)| *p == self.page)
            .map_or("", |(_, l)| *l);
        ui.heading(heading);
        match self.page {
            Page::Search => self.search_page(ui),
            Page::Categories => self.categories_page(ui),
            Page::Updates => self.updates_page(ui),
        }
    }
}

fn main() {
    if let Err(e) = clover_ui::run(AppCenter::new()) {
        eprintln!("clover-appcenter: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_primeiro_sem_repetir_pacote() {
        let app = Component {
            id: "org.gimp.GIMP".into(),
            name: "GIMP".into(),
            package: "gimp".into(),
            ..Component::default()
        };
        let package = |name: &str, installed| Package {
            name: name.into(),
            summary: String::new(),
            installed,
        };
        let items = merge(
            vec![app],
            vec![package("gimp", false), package("gimp-data", true)],
            &["gimp".into()],
        );
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].name, "GIMP");
        assert!(items[0].installed && items[0].component.is_some());
        assert_eq!(items[1].package, "gimp-data");
        assert!(items[1].installed && items[1].component.is_none());
    }
}
