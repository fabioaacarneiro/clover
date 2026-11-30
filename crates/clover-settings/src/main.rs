//! Configurações do clover, no estilo do app Configurações do Windows 10: menu à
//! esquerda, página à direita. Grava em `~/.config/clover/settings.lua` (D15).
//!
//! Uso: `clover-settings [página]` — `network`, `bluetooth`, `sound`, `display`,
//! `personalization`, `windows`, `mouse`, `keyboard`, `shortcuts`, `startup`,
//! `users`, `about`.
//!
//! Onde está o quê: `store.rs` (o arquivo das escolhas), `background.rs` (trabalho
//! em segundo plano), `pages/` (uma página por arquivo).

mod background;
mod fonts;
mod pages;
mod store;

use clover_config::outputs_info::{self, OutputInfo};
use clover_system::bluetooth::Device;
use clover_system::network::{Connection, WifiNetwork};
use clover_ui::{App, Ui};

use background::Background;
use clover_system::users::User;
use store::Store;

/// As páginas, na ordem do menu (como no Windows 10: sistema, aparelhos, rede...).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Display,
    Sound,
    Network,
    Bluetooth,
    Personalization,
    Windows,
    Mouse,
    Keyboard,
    Shortcuts,
    Startup,
    Users,
    About,
}

const PAGES: [Page; 12] = [
    Page::Display,
    Page::Sound,
    Page::Network,
    Page::Bluetooth,
    Page::Personalization,
    Page::Windows,
    Page::Mouse,
    Page::Keyboard,
    Page::Shortcuts,
    Page::Startup,
    Page::Users,
    Page::About,
];

impl Page {
    fn label(self) -> &'static str {
        match self {
            Page::Display => "Display",
            Page::Sound => "Sound",
            Page::Network => "Network & Internet",
            Page::Bluetooth => "Bluetooth",
            Page::Personalization => "Personalization",
            Page::Windows => "Windows",
            Page::Mouse => "Mouse & touchpad",
            Page::Keyboard => "Keyboard",
            Page::Shortcuts => "Shortcuts",
            Page::Startup => "Startup apps",
            Page::Users => "Accounts",
            Page::About => "About",
        }
    }

    /// O nome da página na linha de comando.
    fn from_arg(arg: &str) -> Option<Page> {
        let page = match arg {
            "display" => Page::Display,
            "sound" => Page::Sound,
            "network" => Page::Network,
            "bluetooth" => Page::Bluetooth,
            "personalization" => Page::Personalization,
            "windows" => Page::Windows,
            "mouse" => Page::Mouse,
            "keyboard" => Page::Keyboard,
            "shortcuts" => Page::Shortcuts,
            "startup" => Page::Startup,
            "users" => Page::Users,
            "about" => Page::About,
            _ => return None,
        };
        Some(page)
    }
}

pub struct Settings {
    store: Store,
    page: Page,
    /// Campos de texto (só gravam com "Save"/"Add").
    wallpaper_path: String,
    /// A aba da página Personalization (Background, Colors, Taskbar, Fonts).
    personalization_tab: usize,
    /// O seletor de imagem aberto ("Browse" do papel de parede).
    picture_chooser: Option<clover_ui::FileChooser>,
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
            wallpaper_path,
            personalization_tab: 0,
            picture_chooser: None,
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
            outputs: Vec::new(),
            users: Vec::new(),
            shortcut_edit: None,
            shortcut_message: None,
        };
        settings.open_page(page);
        settings
    }

    /// Ao entrar numa página, lê o que ela mostra.
    fn open_page(&mut self, page: Page) {
        self.page = page;
        match page {
            Page::Network => self.refresh_network(),
            Page::Bluetooth => self.refresh_bluetooth(),
            Page::Sound => self.volume = clover_system::audio::volume(),
            Page::Display => self.outputs = outputs_info::read_current(),
            Page::Users => self.users = clover_system::users::people(),
            _ => {}
        }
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
        let menu_bg = ui.theme().colors.menu;
        let mut go_to = None;
        ui.sidebar(260.0, menu_bg, |ui| {
            ui.padding(12.0);
            ui.subheading("Settings");
            ui.space(4.0);
            for page in PAGES {
                if ui.nav_item(page.label(), self.page == page).clicked {
                    go_to = Some(page);
                }
            }
        });
        if let Some(page) = go_to {
            self.open_page(page);
        }
        ui.padding(28.0);
        ui.heading(self.page.label());
        ui.space(8.0);
        if let Some(error) = self.store.error.clone() {
            ui.label(&format!("Could not save: {error}"));
        }
        // As páginas compridas rolam.
        ui.scroll_area(self.page.label(), 0.0, |ui| match self.page {
            Page::Display => self.page_display(ui),
            Page::Sound => self.page_sound(ui),
            Page::Network => self.page_network(ui),
            Page::Bluetooth => self.page_bluetooth(ui),
            Page::Personalization => self.page_personalization(ui),
            Page::Windows => self.page_windows(ui),
            Page::Mouse => self.page_mouse(ui),
            Page::Keyboard => self.page_keyboard(ui),
            Page::Shortcuts => self.page_shortcuts(ui),
            Page::Startup => self.page_startup(ui),
            Page::Users => self.page_users(ui),
            Page::About => self.page_about(ui),
        });
    }
}

fn main() {
    let page = std::env::args()
        .nth(1)
        .and_then(|a| Page::from_arg(&a))
        .unwrap_or(Page::Display);
    if let Err(e) = clover_ui::run(Settings::new(page)) {
        eprintln!("clover-settings: {e}");
        std::process::exit(1);
    }
}
