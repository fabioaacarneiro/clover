//! Configurações do clover, no estilo do app Configurações do Windows 10: página
//! inicial com a grade das categorias e a busca; dentro de uma categoria, o painel da
//! esquerda (voltar, Home, busca, subpáginas) e a página à direita. Grava em
//! `~/.config/clover/settings.lua` (D15).
//!
//! Uso: `clover-settings [página]` — sem nome (ou `home`), a página inicial; os nomes
//! estão em `catalog::Page::from_arg` (`network`, `wifi`, `bluetooth`, `display`...).
//!
//! Onde está o quê: `catalog.rs` (categorias, páginas, busca, histórico — sem tela),
//! `home.rs` (página inicial), `nav.rs` (painel da esquerda, busca e links),
//! `store.rs` (o arquivo das escolhas), `background.rs` (trabalho em segundo plano),
//! `pages/` (uma página por arquivo).

mod background;
mod catalog;
mod fonts;
mod home;
mod nav;
mod pages;
mod store;

use clover_config::outputs_info::{self, OutputInfo};
use clover_system::bluetooth::Device;
use clover_system::network::{Connection, WifiNetwork};
use clover_ui::{App, Ui};

use background::Background;
use catalog::Page;
use clover_system::users::User;
use store::Store;

pub struct Settings {
    store: Store,
    page: Page,
    /// As páginas vistas antes da atual (o botão voltar).
    history: Vec<Page>,
    /// O texto da busca "Find a setting".
    find: String,
    /// Campos de texto (só gravam com "Save"/"Add").
    wallpaper_path: String,
    /// O seletor de imagem aberto ("Browse" do papel de parede).
    picture_chooser: Option<clover_ui::FileChooser>,
    /// Para qual monitor o seletor está escolhendo (`None` = a imagem de todos).
    picture_for_output: Option<String>,
    /// As fontes instaladas (lidas na primeira vez que a aba Fonts abre).
    font_families: Vec<String>,
    keyboard_layout: String,
    new_autostart: String,
    new_user: String,
    password: String,
    /// Rede: (conexão, Wi-Fi ligado, redes), lida em segundo plano.
    wifi: Background<(Connection, bool, Vec<WifiNetwork>)>,
    connecting: Background<bool>,
    chosen_network: Option<String>,
    network_message: Option<String>,
    bluetooth: Background<(Option<bool>, Vec<Device>)>,
    volume: Option<(f32, bool)>,
    /// Página Power & sleep: há bateria (mostra os itens "On battery power").
    has_battery: bool,
    /// Página Display: o brilho (`None` = sem luz de fundo) e quando foi lido (relido
    /// a cada 1 s para acompanhar as teclas de brilho).
    brightness: Option<u8>,
    brightness_read_at: std::time::Instant,
    outputs: Vec<OutputInfo>,
    users: Vec<User>,
    /// Atalho sendo mudado ou criado na página Shortcuts.
    shortcut_edit: Option<pages::shortcuts::ShortcutEdit>,
    shortcut_message: Option<String>,
}

impl Settings {
    fn new(page: Page) -> Self {
        let store = Store::open();
        let wallpaper_path = store.config.wallpaper.path.clone();
        let keyboard_layout = store.config.input.keyboard.layout.clone();
        let mut settings = Settings {
            store,
            page,
            history: Vec::new(),
            find: String::new(),
            wallpaper_path,
            picture_chooser: None,
            picture_for_output: None,
            font_families: Vec::new(),
            keyboard_layout,
            new_autostart: String::new(),
            new_user: String::new(),
            password: String::new(),
            wifi: Background::new(),
            connecting: Background::new(),
            chosen_network: None,
            network_message: None,
            bluetooth: Background::new(),
            volume: None,
            has_battery: false,
            brightness: None,
            brightness_read_at: std::time::Instant::now(),
            outputs: Vec::new(),
            users: Vec::new(),
            shortcut_edit: None,
            shortcut_message: None,
        };
        settings.load_page(page);
        settings
    }

    /// Vai para outra página (o voltar leva de volta a esta).
    fn open_page(&mut self, page: Page) {
        let history = std::mem::take(&mut self.history);
        self.history = catalog::history_after_open(history, self.page, page);
        self.page = page;
        self.find.clear();
        self.load_page(page);
    }

    /// O botão voltar: a página anterior, se houver.
    fn go_back(&mut self) {
        let history = std::mem::take(&mut self.history);
        let (history, previous) = catalog::history_after_back(history);
        self.history = history;
        if let Some(page) = previous {
            self.page = page;
            self.find.clear();
            self.load_page(page);
        }
    }

    /// Ao entrar numa página, lê o que ela mostra (e esquece o seletor de imagem da
    /// página Background, que não deve reaparecer aberto ao voltar).
    fn load_page(&mut self, page: Page) {
        self.picture_chooser = None;
        match page {
            Page::Status | Page::Wifi => self.refresh_network(),
            Page::Bluetooth => self.refresh_bluetooth(),
            Page::Sound => self.volume = clover_system::audio::volume(),
            Page::Power => self.has_battery = has_battery(),
            Page::Display => {
                self.outputs = outputs_info::read_current();
                self.read_brightness();
            }
            // O Background também lista os monitores ("One picture per display").
            Page::Background => self.outputs = outputs_info::read_current(),
            Page::Users => self.users = clover_system::users::people(),
            _ => {}
        }
    }

    /// Lê o brilho da tela (a página Display mostra e acompanha as teclas).
    fn read_brightness(&mut self) {
        self.brightness = clover_system::brightness::brightness();
        self.brightness_read_at = std::time::Instant::now();
    }

    /// Roda um comando no terminal, à vista (para o que pede senha de administrador).
    /// No modo de teste do sistema só anota em `~/system.log`.
    fn run_in_terminal(&mut self, command: &str) {
        if clover_system::fake() {
            clover_system::run("sh", &["-c", command]);
            return;
        }
        let terminal = clover_config::resolve_terminal(&self.store.config.general.terminal);
        let wait = format!("{command}; echo; echo 'Press Enter to close'; read _");
        let args = clover_config::terminal_command(&terminal, &wait);
        let _ = std::process::Command::new(&args[0]).args(&args[1..]).spawn();
    }

    // ---------------------------------------------------------------------
    // Controles ligados ao settings.lua
    // ---------------------------------------------------------------------

    /// Aviso quando o `config.lua` decide (o controle fica sem efeito). Devolve se
    /// está fixado.
    fn fixed_note(&self, ui: &mut Ui, path: &str) -> bool {
        let fixed = self.store.is_fixed(path);
        if fixed {
            ui.label_dim("Set in config.lua (it wins over Settings).");
        }
        fixed
    }

    fn toggle(&mut self, ui: &mut Ui, label: &str, path: &str, current: bool) {
        let mut value = current;
        let changed = ui.toggle(label, &mut value).changed;
        let fixed = self.fixed_note(ui, path);
        if changed && !fixed {
            self.store.set_bool(path, value);
        }
    }

    fn slider(&mut self, ui: &mut Ui, label: &str, path: &str, current: f64, range: (f64, f64)) {
        let mut value = current;
        let changed = ui.slider(label, &mut value, range.0, range.1).changed;
        let fixed = self.fixed_note(ui, path);
        if changed && !fixed {
            self.store.set_number(path, (value * 100.0).round() / 100.0);
        }
    }

    /// Slider de um campo inteiro do config (espaços, repetição do teclado): grava o
    /// número sem casas. Um `0.21` num campo inteiro faz o clover não conseguir ler o
    /// `settings.lua` e ignorar a configuração inteira.
    fn int_slider(&mut self, ui: &mut Ui, label: &str, path: &str, current: f64, range: (f64, f64)) {
        let mut value = current;
        let changed = ui.slider(label, &mut value, range.0, range.1).changed;
        let fixed = self.fixed_note(ui, path);
        if changed && !fixed {
            self.store.set_number(path, value.round());
        }
    }

    /// Opções exclusivas: `options` = (texto do config, rótulo).
    fn choice(&mut self, ui: &mut Ui, label: &str, path: &str, options: &[(&str, &str)], current: &str) {
        ui.label(label);
        let labels: Vec<&str> = options.iter().map(|(_, l)| *l).collect();
        let mut index = options.iter().position(|(v, _)| *v == current).unwrap_or(0);
        let changed = ui.radio_group(&labels, &mut index);
        let fixed = self.fixed_note(ui, path);
        if changed && !fixed {
            self.store.set_text(path, options[index].0);
        }
        ui.space(8.0);
    }
}

impl App for Settings {
    fn title(&self) -> String {
        "Settings".into()
    }

    fn app_id(&self) -> String {
        "clover-settings".into()
    }

    fn size(&self) -> (u32, u32) {
        (980, 720)
    }

    fn tick(&mut self) -> bool {
        let mut changed = self.wifi.poll() | self.bluetooth.poll();
        if self.store.reload_if_changed() {
            changed = true;
        }
        if self.page == Page::Display && self.brightness_read_at.elapsed().as_secs() >= 1 {
            let before = self.brightness;
            self.read_brightness();
            changed |= self.brightness != before;
        }
        if self.connecting.poll() {
            let ok = self.connecting.value == Some(true);
            self.network_message = Some(if ok {
                "Connected.".into()
            } else {
                "Could not connect.".into()
            });
            self.refresh_network();
            changed = true;
        }
        changed
    }

    fn ui(&mut self, ui: &mut Ui) {
        let Some(category) = self.page.category() else {
            if let Some(page) = self.home(ui) {
                self.open_page(page);
            }
            return;
        };
        let menu_bg = ui.theme().colors.menu;
        let mut action = None;
        ui.sidebar(nav::NAV_W, menu_bg, |ui| action = self.nav_pane(ui, category));
        match action {
            Some(nav::NavAction::Back) => self.go_back(),
            Some(nav::NavAction::Open(page)) => self.open_page(page),
            None => {}
        }
        ui.padding(28.0);
        ui.heading(self.page.label());
        ui.space(8.0);
        if let Some(error) = self.store.error.clone() {
            ui.label(&format!("Could not save: {error}"));
        }
        // As páginas compridas rolam; os links "Related settings" ficam no fim.
        let mut link = None;
        ui.scroll_area(self.page.label(), 0.0, |ui| {
            self.page_content(ui);
            link = nav::related_settings(ui, self.page);
        });
        if let Some(page) = link {
            self.open_page(page);
        }
    }
}

impl Settings {
    /// O conteúdo da página aberta.
    fn page_content(&mut self, ui: &mut Ui) {
        match self.page {
            Page::Home => {}
            Page::Display => self.page_display(ui),
            Page::Sound => self.page_sound(ui),
            Page::Power => self.page_power(ui),
            Page::Multitasking => self.page_multitasking(ui),
            Page::About => self.page_about(ui),
            Page::Bluetooth => self.page_bluetooth(ui),
            Page::Mouse => self.page_mouse(ui),
            Page::Keyboard => self.page_keyboard(ui),
            Page::Shortcuts => self.page_shortcuts(ui),
            Page::Status => self.page_status(ui),
            Page::Wifi => self.page_wifi(ui),
            Page::Background => self.page_background(ui),
            Page::Colors => self.page_colors(ui),
            Page::Taskbar => self.page_taskbar(ui),
            Page::Fonts => self.page_fonts(ui),
            Page::Startup => self.page_startup(ui),
            Page::Users => self.page_users(ui),
        }
    }
}

/// O computador tem bateria (as Configurações mostram os itens "On battery power").
fn has_battery() -> bool {
    clover_system::battery::read(std::path::Path::new("/sys/class/power_supply")).is_some()
}

fn main() {
    // Sem nome, a página inicial (como o Configurações do Windows 10).
    let page = std::env::args()
        .nth(1)
        .map(|arg| Page::from_arg(&arg))
        .unwrap_or(Page::Home);
    if let Err(e) = clover_ui::run(Settings::new(page)) {
        eprintln!("clover-settings: {e}");
        std::process::exit(1);
    }
}
