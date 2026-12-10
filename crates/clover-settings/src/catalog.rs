//! O catálogo das Configurações, sem tela: as categorias da página inicial, as
//! páginas de cada uma, os nomes, as palavras da busca, os links "Related settings",
//! os nomes da linha de comando e o histórico do botão voltar.
//!
//! Tudo aqui é lógica pura (testada no fim do arquivo); o desenho fica em
//! `home.rs`, `nav.rs` e `pages/`.

/// As categorias da página inicial, na ordem do Windows 10 (só as que o clover tem).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Category {
    System,
    Devices,
    Network,
    Personalization,
    Apps,
    Accounts,
}

pub const CATEGORIES: [Category; 6] = [
    Category::System,
    Category::Devices,
    Category::Network,
    Category::Personalization,
    Category::Apps,
    Category::Accounts,
];

/// Uma página do app. `Home` é a página inicial com a grade das categorias.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    Home,
    Display,
    Sound,
    Power,
    Multitasking,
    About,
    Bluetooth,
    Mouse,
    Keyboard,
    Shortcuts,
    Status,
    Wifi,
    Background,
    Colors,
    Taskbar,
    Fonts,
    Startup,
    Users,
}

/// Todas as páginas menos a `Home`, na ordem das categorias (é a ordem da busca).
pub const PAGES: [Page; 17] = [
    Page::Display,
    Page::Sound,
    Page::Power,
    Page::Multitasking,
    Page::About,
    Page::Bluetooth,
    Page::Mouse,
    Page::Keyboard,
    Page::Shortcuts,
    Page::Status,
    Page::Wifi,
    Page::Background,
    Page::Colors,
    Page::Taskbar,
    Page::Fonts,
    Page::Startup,
    Page::Users,
];

/// Quantos resultados a busca mostra, no máximo.
pub const MAX_RESULTS: usize = 8;

impl Category {
    pub fn label(self) -> &'static str {
        match self {
            Category::System => "System",
            Category::Devices => "Devices",
            Category::Network => "Network & Internet",
            Category::Personalization => "Personalization",
            Category::Apps => "Apps",
            Category::Accounts => "Accounts",
        }
    }

    /// A linha embaixo do nome, no ladrilho da página inicial.
    pub fn description(self) -> &'static str {
        match self {
            Category::System => "Display, sound, power, multitasking",
            Category::Devices => "Bluetooth, mouse, keyboard",
            Category::Network => "Wi-Fi, network status",
            Category::Personalization => "Background, colors, taskbar, fonts",
            Category::Apps => "Startup apps",
            Category::Accounts => "Family & other users",
        }
    }

    /// As páginas da categoria, na ordem do painel da esquerda.
    pub fn pages(self) -> &'static [Page] {
        match self {
            Category::System => &[
                Page::Display,
                Page::Sound,
                Page::Power,
                Page::Multitasking,
                Page::About,
            ],
            Category::Devices => &[Page::Bluetooth, Page::Mouse, Page::Keyboard, Page::Shortcuts],
            Category::Network => &[Page::Status, Page::Wifi],
            Category::Personalization => &[Page::Background, Page::Colors, Page::Taskbar, Page::Fonts],
            Category::Apps => &[Page::Startup],
            Category::Accounts => &[Page::Users],
        }
    }

    /// A página que abre ao clicar no ladrilho (a primeira da categoria).
    pub fn first_page(self) -> Page {
        self.pages()[0]
    }
}

impl Page {
    pub fn label(self) -> &'static str {
        match self {
            Page::Home => "Home",
            Page::Display => "Display",
            Page::Sound => "Sound",
            Page::Power => "Power & sleep",
            Page::Multitasking => "Multitasking",
            Page::About => "About",
            Page::Bluetooth => "Bluetooth & other devices",
            Page::Mouse => "Mouse & touchpad",
            Page::Keyboard => "Keyboard",
            Page::Shortcuts => "Keyboard shortcuts",
            Page::Status => "Status",
            Page::Wifi => "Wi-Fi",
            Page::Background => "Background",
            Page::Colors => "Colors",
            Page::Taskbar => "Taskbar",
            Page::Fonts => "Fonts",
            Page::Startup => "Startup",
            Page::Users => "Family & other users",
        }
    }

    /// A categoria da página (`None` só para a `Home`).
    pub fn category(self) -> Option<Category> {
        CATEGORIES.into_iter().find(|c| c.pages().contains(&self))
    }

    /// Outras palavras que acham a página na busca (além do nome).
    pub fn keywords(self) -> &'static [&'static str] {
        match self {
            Page::Home => &[],
            Page::Display => &["resolution", "scale", "monitor", "screen"],
            Page::Sound => &["volume", "audio", "speaker", "mute"],
            Page::Power => &["power", "sleep", "screen", "suspend", "battery"],
            Page::Multitasking => &["windows", "tiling", "snap", "gaps", "focus", "float", "mode"],
            Page::About => &["system", "version", "info", "computer"],
            Page::Bluetooth => &["devices", "pair", "headphones"],
            Page::Mouse => &["pointer", "touchpad", "cursor", "speed", "scroll"],
            Page::Keyboard => &["layout", "repeat", "typing"],
            Page::Shortcuts => &["hotkeys", "keys", "bindings"],
            Page::Status => &["network", "connection", "ethernet", "internet"],
            Page::Wifi => &["wifi", "wireless", "wlan", "network"],
            Page::Background => &["wallpaper", "picture", "image", "desktop"],
            Page::Colors => &["accent", "color", "theme"],
            Page::Taskbar => &["panel", "bar"],
            Page::Fonts => &["font", "text", "size"],
            Page::Startup => &["autostart", "login", "programs"],
            Page::Users => &["accounts", "user", "password", "family"],
        }
    }

    /// Os links do bloco "Related settings" no fim da página.
    pub fn related(self) -> &'static [Page] {
        match self {
            Page::Display => &[Page::Background, Page::Multitasking],
            Page::Sound => &[Page::Bluetooth],
            Page::Power => &[Page::Display],
            Page::Multitasking => &[Page::Shortcuts, Page::Display],
            Page::About => &[Page::Users],
            Page::Bluetooth => &[Page::Sound, Page::Mouse],
            Page::Mouse => &[Page::Keyboard],
            Page::Keyboard => &[Page::Shortcuts],
            Page::Shortcuts => &[Page::Multitasking, Page::Keyboard],
            Page::Status => &[Page::Wifi],
            Page::Wifi => &[Page::Status],
            Page::Background => &[Page::Colors, Page::Display],
            Page::Colors => &[Page::Background],
            Page::Taskbar => &[Page::Colors],
            Page::Fonts => &[Page::Colors],
            Page::Users => &[Page::About],
            Page::Home | Page::Startup => &[],
        }
    }

    /// A página com o nome da linha de comando (`clover-settings network`). Os nomes
    /// antigos continuam valendo; um nome desconhecido abre a página inicial.
    pub fn from_arg(arg: &str) -> Page {
        match arg {
            "display" => Page::Display,
            "sound" => Page::Sound,
            "power" => Page::Power,
            "network" | "status" => Page::Status,
            "wifi" => Page::Wifi,
            "bluetooth" => Page::Bluetooth,
            "personalization" | "background" => Page::Background,
            "colors" => Page::Colors,
            "taskbar" => Page::Taskbar,
            "fonts" => Page::Fonts,
            "windows" | "multitasking" => Page::Multitasking,
            "mouse" => Page::Mouse,
            "keyboard" => Page::Keyboard,
            "shortcuts" => Page::Shortcuts,
            "startup" => Page::Startup,
            "users" => Page::Users,
            "about" => Page::About,
            _ => Page::Home,
        }
    }
}

/// A busca "Find a setting": primeiro as páginas cujo nome tem o texto, depois as que
/// têm uma palavra-chave com ele; sem diferenciar maiúsculas; até `MAX_RESULTS`.
pub fn search(query: &str) -> Vec<Page> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut found = Vec::new();
    for page in PAGES {
        if page.label().to_lowercase().contains(&query) {
            found.push(page);
        }
    }
    for page in PAGES {
        let by_keyword = page.keywords().iter().any(|k| k.contains(&query));
        if by_keyword && !found.contains(&page) {
            found.push(page);
        }
    }
    found.truncate(MAX_RESULTS);
    found
}

/// O histórico depois de sair de `current` para `next` (o voltar leva a `current`).
pub fn history_after_open(mut history: Vec<Page>, current: Page, next: Page) -> Vec<Page> {
    if current != next {
        history.push(current);
    }
    history
}

/// O voltar: a página anterior (se houver) e o histórico sem ela.
pub fn history_after_back(mut history: Vec<Page>) -> (Vec<Page>, Option<Page>) {
    let previous = history.pop();
    (history, previous)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_pagina_em_uma_categoria() {
        for page in PAGES {
            let count = CATEGORIES.iter().filter(|c| c.pages().contains(&page)).count();
            assert_eq!(count, 1, "{page:?}");
        }
        assert_eq!(Page::Home.category(), None);
        // A ordem de PAGES é a das categorias.
        let in_order: Vec<Page> = CATEGORIES.iter().flat_map(|c| c.pages().to_vec()).collect();
        assert_eq!(in_order, PAGES.to_vec());
    }

    #[test]
    fn ordem_da_spec() {
        let labels: Vec<&str> = CATEGORIES.iter().map(|c| c.label()).collect();
        assert_eq!(
            labels,
            [
                "System",
                "Devices",
                "Network & Internet",
                "Personalization",
                "Apps",
                "Accounts"
            ]
        );
        let devices: Vec<&str> = Category::Devices.pages().iter().map(|p| p.label()).collect();
        assert_eq!(
            devices,
            [
                "Bluetooth & other devices",
                "Mouse & touchpad",
                "Keyboard",
                "Keyboard shortcuts"
            ]
        );
        assert_eq!(Category::Personalization.first_page(), Page::Background);
    }

    #[test]
    fn nomes_da_linha_de_comando() {
        assert_eq!(Page::from_arg("network"), Page::Status);
        assert_eq!(Page::from_arg("personalization"), Page::Background);
        assert_eq!(Page::from_arg("windows"), Page::Multitasking);
        assert_eq!(Page::from_arg("wifi"), Page::Wifi);
        assert_eq!(Page::from_arg("users"), Page::Users);
        assert_eq!(Page::from_arg("home"), Page::Home);
        assert_eq!(Page::from_arg("xyz"), Page::Home);
    }

    #[test]
    fn busca() {
        assert_eq!(search("wallpaper"), vec![Page::Background]);
        assert_eq!(search("WIFI"), vec![Page::Wifi]);
        assert_eq!(search("tiling"), vec![Page::Multitasking]);
        assert!(search("qwerty123").is_empty());
        assert!(search("  ").is_empty());
        // Nome antes de palavra-chave: "key" acha "Keyboard" e "Keyboard shortcuts"
        // pelo nome e depois "Keyboard shortcuts" de novo pela palavra "keys" (sem
        // repetir).
        assert_eq!(search("key"), vec![Page::Keyboard, Page::Shortcuts]);
        assert_eq!(search("network"), vec![Page::Status, Page::Wifi]);
        assert!(search("e").len() <= MAX_RESULTS);
    }

    #[test]
    fn historico() {
        let h = history_after_open(Vec::new(), Page::Home, Page::Display);
        let h = history_after_open(h, Page::Display, Page::Sound);
        let (h, back) = history_after_back(h);
        assert_eq!(back, Some(Page::Display));
        let (h, back) = history_after_back(h);
        assert_eq!(back, Some(Page::Home));
        assert_eq!(history_after_back(h), (Vec::new(), None));
        // Abrir a mesma página não empilha.
        assert!(history_after_open(Vec::new(), Page::Sound, Page::Sound).is_empty());
    }

    #[test]
    fn links_relacionados_sao_paginas_de_verdade() {
        for page in PAGES {
            for linked in page.related() {
                assert_ne!(*linked, Page::Home);
                assert_ne!(*linked, page);
            }
        }
        assert!(Page::Display.related().contains(&Page::Background));
    }
}
