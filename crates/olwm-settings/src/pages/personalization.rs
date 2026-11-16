//! Personalização: papel de parede, cor de destaque, painel.

use olwm_config::{Color, Fit, PanelPosition, WallpaperMode};
use olwm_ui::{Rect, Ui};

use crate::Settings;

/// Cores de destaque oferecidas (as do Windows 10).
const ACCENTS: [u32; 8] = [
    0x0078D7, 0x0063B1, 0x8E8CD8, 0x6B69D6, 0xE81123, 0xCA5010, 0x10893E, 0x00B7C3,
];

impl Settings {
    pub fn page_personalization(&mut self, ui: &mut Ui) {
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
}
