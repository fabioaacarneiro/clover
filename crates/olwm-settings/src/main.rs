//! Configurações do olwm, no estilo do app Configurações do Windows 10: menu à
//! esquerda, página à direita. Grava em `~/.config/olwm/settings.lua` (D15).

mod store;

use olwm_config::{Color, Fit, PanelPosition, WallpaperMode, WmMode};
use olwm_ui::{App, Rect, Ui};

use store::Store;

/// As páginas, na ordem do menu.
const PAGES: [&str; 7] = [
    "Personalization",
    "Windows",
    "Mouse & touchpad",
    "Keyboard",
    "Shortcuts",
    "Startup apps",
    "About",
];

/// Cores de destaque oferecidas (as do Windows 10).
const ACCENTS: [u32; 8] = [
    0x0078D7, 0x0063B1, 0x8E8CD8, 0x6B69D6, 0xE81123, 0xCA5010, 0x10893E, 0x00B7C3,
];

struct Settings {
    store: Store,
    page: usize,
    /// Campos de texto (só gravam com "Save").
    wallpaper_path: String,
    keyboard_layout: String,
    new_autostart: String,
}

impl Settings {
    fn new() -> Self {
        let store = Store::open();
        let wallpaper_path = store.config.wallpaper.path.clone();
        let keyboard_layout = store.config.input.keyboard.layout.clone();
        Settings {
            store,
            page: 0,
            wallpaper_path,
            keyboard_layout,
            new_autostart: String::new(),
        }
    }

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

    // ---------------------------------------------------------------------
    // Páginas
    // ---------------------------------------------------------------------

    fn personalization(&mut self, ui: &mut Ui) {
        ui.subheading("Background");
        ui.label("Picture (path)");
        ui.row(|ui| {
            ui.text_input(
                "wallpaper",
                &mut self.wallpaper_path,
                "/home/you/Pictures/wallpaper.jpg",
            );
            if ui.button("Save").clicked {
                let path = self.wallpaper_path.clone();
                self.store.set_text("wallpaper.path", &path);
            }
        });
        let fit = match self.store.config.wallpaper.fit {
            Fit::Fill => "fill",
            Fit::Fit => "fit",
            Fit::Stretch => "stretch",
            Fit::Center => "center",
        };
        let fits = [
            ("fill", "Fill"),
            ("fit", "Fit"),
            ("stretch", "Stretch"),
            ("center", "Center"),
        ];
        self.choice(ui, "Choose a fit", "wallpaper.fit", &fits, fit);
        let mode = match self.store.config.wallpaper.mode {
            WallpaperMode::Same => "same",
            WallpaperMode::PerOutput => "per_output",
            WallpaperMode::Span => "span",
        };
        let modes = [
            ("same", "Same picture on every display"),
            ("per_output", "One picture per display"),
            ("span", "Span across displays"),
        ];
        self.choice(ui, "Multiple displays", "wallpaper.mode", &modes, mode);

        ui.subheading("Accent color");
        let current = self.store.config.theme.colors.accent;
        let mut picked = None;
        ui.row(|ui| {
            for hex in ACCENTS {
                let color = Color::hex(hex);
                let r = ui.allocate(40.0, 40.0);
                let id = olwm_ui::widgets::id_from(&format!("accent{hex}"));
                let resp = ui.interact(id, r);
                ui.fill(r, color);
                if color == current || resp.hovered {
                    ui.stroke(Rect::new(r.x, r.y, r.w, r.h), 2.0, Color::hex(0xFFFFFF));
                }
                if resp.clicked {
                    picked = Some(color);
                }
            }
        });
        if let Some(color) = picked {
            self.store.set_text("theme.colors.accent", &color.to_string());
            self.store
                .set_text("theme.colors.tiling_focused", &color.to_string());
        }

        ui.subheading("Taskbar");
        let position = match self.store.config.panel.position {
            PanelPosition::Top => "top",
            _ => "bottom",
        };
        self.choice(
            ui,
            "Taskbar location on screen",
            "panel.position",
            &[("bottom", "Bottom"), ("top", "Top")],
            position,
        );
        let enabled = self.store.config.panel.enabled;
        self.toggle(ui, "Show the taskbar", "panel.enabled", enabled);
    }

    fn windows(&mut self, ui: &mut Ui) {
        ui.subheading("Layout mode at startup");
        let mode = match self.store.config.general.mode {
            WmMode::Float => "float",
            WmMode::Tiling => "tiling",
        };
        let modes = [
            ("float", "Floating windows (Windows 10)"),
            ("tiling", "Tiling (i3)"),
        ];
        self.choice(
            ui,
            "Switch at any time with Mod+Shift+T.",
            "general.mode",
            &modes,
            mode,
        );

        ui.subheading("Floating windows");
        let snap = self.store.config.float.snap;
        self.toggle(ui, "Snap windows to screen edges", "float.snap", snap);
        let ffm = self.store.config.float.focus_follows_mouse;
        self.toggle(ui, "Focus follows the mouse", "float.focus_follows_mouse", ffm);

        ui.subheading("Tiling");
        let titlebars = self.store.config.tiling.titlebars;
        self.toggle(ui, "Title bars on tiled windows", "tiling.titlebars", titlebars);
        let tffm = self.store.config.tiling.focus_follows_mouse;
        self.toggle(
            ui,
            "Focus follows the mouse (tiling)",
            "tiling.focus_follows_mouse",
            tffm,
        );
        let inner = self.store.config.tiling.gaps_inner as f64;
        self.slider(
            ui,
            "Gaps between windows",
            "tiling.gaps_inner",
            inner.round(),
            (0.0, 32.0),
        );
        let outer = self.store.config.tiling.gaps_outer as f64;
        self.slider(
            ui,
            "Gaps at the screen edges",
            "tiling.gaps_outer",
            outer.round(),
            (0.0, 32.0),
        );
    }

    fn mouse(&mut self, ui: &mut Ui) {
        let m = self.store.config.input.mouse.clone();
        let t = self.store.config.input.touchpad.clone();
        ui.subheading("Mouse");
        self.slider(ui, "Cursor speed", "input.mouse.speed", m.speed, (-1.0, 1.0));
        self.toggle(
            ui,
            "Natural scrolling",
            "input.mouse.natural_scroll",
            m.natural_scroll,
        );
        self.toggle(
            ui,
            "Left-handed buttons",
            "input.mouse.left_handed",
            m.left_handed,
        );
        ui.subheading("Touchpad");
        self.slider(ui, "Touchpad speed", "input.touchpad.speed", t.speed, (-1.0, 1.0));
        self.toggle(ui, "Tap to click", "input.touchpad.tap_to_click", t.tap_to_click);
        self.toggle(
            ui,
            "Natural scrolling (touchpad)",
            "input.touchpad.natural_scroll",
            t.natural_scroll,
        );
        self.toggle(
            ui,
            "Disable while typing",
            "input.touchpad.disable_while_typing",
            t.disable_while_typing,
        );
    }

    fn keyboard(&mut self, ui: &mut Ui) {
        let k = self.store.config.input.keyboard.clone();
        ui.subheading("Layout");
        ui.label("Keyboard layout (xkb name: us, br, de...)");
        ui.row(|ui| {
            ui.text_input("layout", &mut self.keyboard_layout, "us");
            if ui.button("Save").clicked {
                let layout = self.keyboard_layout.clone();
                self.store.set_text("input.keyboard.layout", &layout);
            }
        });
        ui.subheading("Repeat");
        self.slider(
            ui,
            "Repeat delay (ms)",
            "input.keyboard.repeat_delay",
            k.repeat_delay as f64,
            (150.0, 1000.0),
        );
        self.slider(
            ui,
            "Repeat rate (per second)",
            "input.keyboard.repeat_rate",
            k.repeat_rate as f64,
            (5.0, 60.0),
        );
    }

    fn shortcuts(&mut self, ui: &mut Ui) {
        ui.label_dim("Edit shortcuts in config.lua (keys = { ... }); editing here comes later.");
        // A página inteira já rola: a lista vai direto nela.
        let keys = self.store.config.keys.clone();
        let sets = [
            ("Both modes", &keys.global),
            ("Floating (Windows 10)", &keys.float),
            ("Tiling (i3)", &keys.tiling),
        ];
        for (title, set) in sets {
            ui.subheading(title);
            for (combo, action) in set {
                ui.row(|ui| {
                    let r = ui.allocate(220.0, 24.0);
                    let color = ui.theme().colors.window_text;
                    ui.draw_text_in(combo, r, r.x, 14.0, color);
                    ui.label_dim(action);
                });
            }
        }
    }

    fn startup(&mut self, ui: &mut Ui) {
        ui.label("Commands started when you sign in.");
        let mut list = self.store.config.autostart.clone();
        let mut remove = None;
        for (i, command) in list.iter().enumerate() {
            ui.row(|ui| {
                if ui.button("Remove").clicked {
                    remove = Some(i);
                }
                ui.label(command);
            });
        }
        ui.row(|ui| {
            ui.text_input("new", &mut self.new_autostart, "Command (for example: nm-applet)");
            if ui.accent_button("Add").clicked && !self.new_autostart.trim().is_empty() {
                list.push(self.new_autostart.trim().to_string());
                self.new_autostart.clear();
                remove = Some(usize::MAX);
            }
        });
        if let Some(i) = remove {
            if i < list.len() {
                list.remove(i);
            }
            self.store.set_list("autostart", list);
        }
    }

    fn about(&mut self, ui: &mut Ui) {
        ui.label(&format!("olwm {}", env!("CARGO_PKG_VERSION")));
        ui.label_dim(&format!("Your file (wins): {}", self.store.config_path.display()));
        ui.label_dim(&format!(
            "Saved by Settings: {}",
            self.store.settings_path.display()
        ));
    }
}

impl App for Settings {
    fn title(&self) -> String {
        "Settings".into()
    }

    fn app_id(&self) -> String {
        "olwm-settings".into()
    }

    fn size(&self) -> (u32, u32) {
        (960, 640)
    }

    fn ui(&mut self, ui: &mut Ui) {
        let menu_bg = ui.theme().colors.menu;
        ui.sidebar(260.0, menu_bg, |ui| {
            ui.padding(12.0);
            ui.subheading("Settings");
            ui.space(8.0);
            for (i, page) in PAGES.iter().enumerate() {
                if ui.nav_item(page, self.page == i).clicked {
                    self.page = i;
                }
            }
        });
        ui.padding(28.0);
        ui.heading(PAGES[self.page]);
        ui.space(8.0);
        if let Some(error) = self.store.error.clone() {
            ui.label(&format!("Could not save: {error}"));
        }
        // As páginas compridas rolam.
        ui.scroll_area(PAGES[self.page], 0.0, |ui| match self.page {
            0 => self.personalization(ui),
            1 => self.windows(ui),
            2 => self.mouse(ui),
            3 => self.keyboard(ui),
            4 => self.shortcuts(ui),
            5 => self.startup(ui),
            _ => self.about(ui),
        });
    }
}

fn main() {
    if let Err(e) = olwm_ui::run(Settings::new()) {
        eprintln!("olwm-settings: {e}");
        std::process::exit(1);
    }
}
