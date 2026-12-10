//! Personalização, em quatro páginas como no Windows 10: Background (papel de parede,
//! com "Browse" para escolher a imagem), Colors (cor de destaque), Taskbar (painel) e
//! Fonts.

use std::path::PathBuf;

use clover_config::{Color, Fit, PanelPosition, WallpaperMode};
use clover_ui::{Choice, FileChooser, Rect, Ui};

use crate::Settings;
use crate::fonts::installed_families;

/// Cores de destaque oferecidas (as do Windows 10).
const ACCENTS: [u32; 8] = [
    0x0078D7, 0x0063B1, 0x8E8CD8, 0x6B69D6, 0xE81123, 0xCA5010, 0x10893E, 0x00B7C3,
];

/// As imagens que o clover sabe mostrar como papel de parede.
const PICTURE_TYPES: [&str; 4] = ["png", "jpg", "jpeg", "svg"];

impl Settings {
    pub fn page_background(&mut self, ui: &mut Ui) {
        // Escolhendo a imagem: o seletor fica no lugar da página.
        if self.picture_chooser.is_some() {
            self.choose_picture(ui);
            return;
        }
        ui.subheading("Choose your picture");
        ui.label("Picture");
        let mut browse = false;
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
            browse = ui.button("Browse").clicked;
        });
        if browse {
            self.open_picture_chooser(None);
        }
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
        if mode == "per_output" {
            self.picture_per_display(ui);
        }
    }

    /// "One picture per display": cada monitor com a sua imagem e o seu "Browse". O
    /// monitor sem imagem própria usa a de cima ("Picture").
    fn picture_per_display(&mut self, ui: &mut Ui) {
        ui.space(8.0);
        if self.outputs.is_empty() {
            ui.label("No display information yet.");
            return;
        }
        let mut browse_for = None;
        for output in self.outputs.clone() {
            let path = match self.store.config.wallpaper.outputs.get(&output.name) {
                Some(entry) => entry.path.clone(),
                None => "Same as Picture".to_string(),
            };
            ui.label(&format!("{}: {path}", output.name));
            if ui.button(&format!("Browse for {}", output.name)).clicked {
                browse_for = Some(output.name.clone());
            }
        }
        if let Some(name) = browse_for {
            self.open_picture_chooser(Some(name));
        }
    }

    /// Abre o seletor de imagem: para a imagem de todos (`None`) ou de um monitor.
    fn open_picture_chooser(&mut self, output: Option<String>) {
        self.picture_chooser = Some(FileChooser::new(self.pictures_folder(), &PICTURE_TYPES));
        self.picture_for_output = output;
    }

    /// Onde o seletor começa: `~/Pictures` (como o "Browse" do Windows), senão a pasta
    /// da imagem atual, senão a pasta pessoal.
    fn pictures_folder(&self) -> PathBuf {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        let pictures = home.join("Pictures");
        if pictures.is_dir() {
            return pictures;
        }
        let current = PathBuf::from(&self.wallpaper_path);
        match current.parent().filter(|d| d.is_dir()) {
            Some(dir) => dir.to_path_buf(),
            None => home,
        }
    }

    /// O seletor de imagem: escolher grava o papel de parede na hora.
    fn choose_picture(&mut self, ui: &mut Ui) {
        ui.subheading("Choose a picture");
        let Some(chooser) = self.picture_chooser.as_mut() else {
            return;
        };
        match chooser.show(ui) {
            Some(Choice::Picked(path)) => {
                let path = path.display().to_string();
                match self.picture_for_output.take() {
                    Some(name) => {
                        self.store
                            .set_text(&format!("wallpaper.outputs.{name}.path"), &path);
                    }
                    None => {
                        self.wallpaper_path = path.clone();
                        self.store.set_text("wallpaper.path", &path);
                    }
                }
                self.picture_chooser = None;
            }
            Some(Choice::Cancelled) => self.picture_chooser = None,
            None => {}
        }
    }

    pub fn page_colors(&mut self, ui: &mut Ui) {
        ui.subheading("Choose your accent color");
        let current = self.store.config.theme.colors.accent;
        let mut picked = None;
        ui.row(|ui| {
            for hex in ACCENTS {
                let color = Color::hex(hex);
                let r = ui.allocate(40.0, 40.0);
                let id = clover_ui::widgets::id_from(&format!("accent{hex}"));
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
    }

    pub fn page_taskbar(&mut self, ui: &mut Ui) {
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

    /// A fonte da interface (barras de título, painel, menus, apps do clover) e o
    /// tamanho.
    pub fn page_fonts(&mut self, ui: &mut Ui) {
        ui.subheading("Interface font");
        if self.font_families.is_empty() {
            self.font_families = installed_families();
        }
        ui.label("Font for windows, the taskbar and menus");
        let current = self.store.config.theme.font.clone();
        let mut index = self.font_families.iter().position(|f| *f == current).unwrap_or(0);
        let families = self.font_families.clone();
        let changed = ui.dropdown("font", &families, &mut index);
        let fixed = self.fixed_note(ui, "theme.font");
        if changed && !fixed {
            self.store.set_text("theme.font", &families[index]);
        }
        ui.space(8.0);
        let size = self.store.config.theme.font_size as f64;
        let mut value = size;
        ui.label(&format!("Font size: {size:.0}"));
        let slider_changed = ui.slider("Size", &mut value, 9.0, 20.0).changed;
        let size_fixed = self.fixed_note(ui, "theme.font_size");
        if slider_changed && !size_fixed {
            self.store.set_number("theme.font_size", value.round());
        }
    }
}
