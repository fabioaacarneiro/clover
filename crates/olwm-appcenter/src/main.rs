//! Central de apps do olwm: busca pacotes no gerenciador da distro (apt, dnf, pacman,
//! zypper) e instala/remove/atualiza abrindo o terminal com o comando `sudo` à vista
//! (o usuário vê o progresso e digita a senha lá).

mod packages;

use std::sync::mpsc::{Receiver, channel};

use olwm_config::Config;
use olwm_ui::{App, Key, Ui};

use packages::{Action, Manager, Package, detect};

struct AppCenter {
    manager: Option<Manager>,
    page: usize,
    query: String,
    results: Vec<Package>,
    /// Busca rodando em segundo plano (a janela não trava).
    pending: Option<Receiver<Vec<Package>>>,
    status: String,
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
            page: 0,
            query: String::new(),
            results: Vec::new(),
            pending: None,
            status,
        }
    }

    fn search(&mut self) {
        let Some(manager) = self.manager else { return };
        let query = self.query.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.status = format!("Searching for \u{201c}{query}\u{201d}...");
        // A busca vai para outra linha de execução (como uma goroutine); o resultado
        // volta pelo canal e o `tick` o recebe.
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let _ = sender.send(manager.search(&query));
        });
        self.pending = Some(receiver);
    }

    /// Roda o comando num terminal (no modo de teste, só anota num arquivo).
    fn run(&mut self, action: Action, name: &str) {
        let Some(manager) = self.manager else { return };
        let command = manager.command(action, name);
        let result = if manager == Manager::Fake {
            let log = std::env::var("HOME").unwrap_or_default() + "/appcenter.log";
            std::process::Command::new("sh")
                .arg("-c")
                .arg(format!("{command} >> '{log}'"))
                .spawn()
        } else {
            let config = Config::load();
            let terminal = olwm_config::resolve_terminal(&config.general.terminal);
            let wait = format!("{command}; echo; echo 'Press Enter to close'; read _");
            let args = olwm_config::terminal_command(&terminal, &wait);
            std::process::Command::new(&args[0]).args(&args[1..]).spawn()
        };
        self.status = match result {
            Ok(_) => format!("Running: {command}"),
            Err(e) => format!("Cannot run {command}: {e}"),
        };
    }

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
        let mut action = None;
        ui.scroll_area("results", 0.0, |ui| {
            for package in &self.results {
                ui.row(|ui| {
                    let label = if package.installed { "Remove" } else { "Install" };
                    if ui.button(label).clicked {
                        let kind = if package.installed {
                            Action::Remove
                        } else {
                            Action::Install
                        };
                        action = Some((kind, package.name.clone()));
                    }
                    ui.label(&package.name);
                    ui.label_dim(&package.summary);
                });
            }
        });
        if let Some((kind, name)) = action {
            self.run(kind, &name);
        }
    }

    fn updates_page(&mut self, ui: &mut Ui) {
        ui.label("Update every installed app and the system.");
        if ui.accent_button("Update everything").clicked {
            self.run(Action::Upgrade, "");
        }
        ui.label_dim(&self.status.clone());
    }
}

impl App for AppCenter {
    fn title(&self) -> String {
        "App Center".into()
    }

    fn app_id(&self) -> String {
        "olwm-appcenter".into()
    }

    fn tick(&mut self) -> bool {
        let Some(receiver) = &self.pending else {
            return false;
        };
        match receiver.try_recv() {
            Ok(results) => {
                self.status = format!("{} results", results.len());
                self.results = results;
                self.pending = None;
                true
            }
            Err(_) => false,
        }
    }

    fn ui(&mut self, ui: &mut Ui) {
        let pages = ["Search", "Updates"];
        let menu_bg = ui.theme().colors.menu;
        ui.sidebar(220.0, menu_bg, |ui| {
            ui.padding(12.0);
            ui.subheading("App Center");
            ui.space(8.0);
            for (i, page) in pages.iter().enumerate() {
                if ui.nav_item(page, self.page == i).clicked {
                    self.page = i;
                }
            }
        });
        ui.padding(24.0);
        ui.heading(pages[self.page]);
        if self.page == 0 {
            self.search_page(ui);
        } else {
            self.updates_page(ui);
        }
    }
}

fn main() {
    if let Err(e) = olwm_ui::run(AppCenter::new()) {
        eprintln!("olwm-appcenter: {e}");
        std::process::exit(1);
    }
}
