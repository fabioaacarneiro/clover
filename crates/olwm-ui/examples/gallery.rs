//! Mostra todos os widgets (conferência visual).
//! Uso (dentro do olwm): cargo run -p olwm-ui --example gallery

use olwm_ui::{App, Ui};

#[derive(Default)]
struct Gallery {
    page: usize,
    wifi: bool,
    remember: bool,
    speed: f64,
    choice: usize,
    name: String,
    clicks: u32,
}

impl App for Gallery {
    fn title(&self) -> String {
        "Widget gallery".into()
    }

    fn app_id(&self) -> String {
        "olwm-ui-gallery".into()
    }

    fn ui(&mut self, ui: &mut Ui) {
        let pages = ["Controls", "Lists"];
        let left_bg = ui.theme().colors.menu;
        ui.sidebar(240.0, left_bg, |ui| {
            ui.space(12.0);
            for (i, page) in pages.iter().enumerate() {
                if ui.nav_item(page, self.page == i).clicked {
                    self.page = i;
                }
            }
        });
        ui.padding(24.0);
        ui.heading(pages[self.page]);
        if self.page == 0 {
            ui.toggle("Wi-Fi", &mut self.wifi);
            ui.checkbox("Remember me", &mut self.remember);
            ui.slider("Speed", &mut self.speed, -1.0, 1.0);
            ui.radio_group(&["Fill", "Fit", "Stretch", "Center"], &mut self.choice);
            ui.text_input("name", &mut self.name, "Type your name");
            ui.row(|ui| {
                if ui.button("Click me").clicked {
                    self.clicks += 1;
                }
                ui.accent_button("Apply");
                ui.label(&format!("Clicks: {}", self.clicks));
            });
        } else {
            ui.scroll_area("items", 0.0, |ui| {
                for i in 0..40 {
                    ui.list_item(&format!("Item number {i}"), i == 3);
                }
            });
        }
    }
}

fn main() {
    if let Err(e) = olwm_ui::run(Gallery::default()) {
        eprintln!("gallery: {e}");
    }
}
