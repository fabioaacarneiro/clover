//! Mostra todos os widgets (conferência visual).
//! Uso (dentro do clover): cargo run -p clover-ui --example gallery

use clover_ui::{App, Ui};

#[derive(Default)]
struct Gallery {
    page: usize,
    wifi: bool,
    remember: bool,
    speed: f64,
    choice: usize,
    name: String,
    clicks: u32,
    tab: usize,
    font: usize,
    folder_open: bool,
    tree_selected: usize,
}

impl App for Gallery {
    fn title(&self) -> String {
        "Widget gallery".into()
    }

    fn app_id(&self) -> String {
        "clover-ui-gallery".into()
    }

    fn ui(&mut self, ui: &mut Ui) {
        let pages = ["Controls", "Lists", "Choosers"];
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
        } else if self.page == 2 {
            self.choosers(ui);
        } else {
            ui.scroll_area("items", 0.0, |ui| {
                for i in 0..40 {
                    ui.list_item(&format!("Item number {i}"), i == 3);
                }
            });
        }
    }
}

impl Gallery {
    /// Abas, menu suspenso e árvore.
    fn choosers(&mut self, ui: &mut Ui) {
        ui.tabs(&["General", "Advanced", "About"], &mut self.tab);
        let fonts: Vec<String> = ["sans-serif", "serif", "monospace"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        ui.dropdown("font", &fonts, &mut self.font);
        ui.space(8.0);
        if ui
            .tree_node(
                "Documents",
                0,
                Some(&mut self.folder_open),
                self.tree_selected == 0,
            )
            .clicked
        {
            self.tree_selected = 0;
        }
        if self.folder_open {
            for (i, name) in ["Letters", "Taxes"].iter().enumerate() {
                if ui.tree_node(name, 1, None, self.tree_selected == i + 1).clicked {
                    self.tree_selected = i + 1;
                }
            }
        }
    }
}

fn main() {
    if let Err(e) = clover_ui::run(Gallery::default()) {
        eprintln!("gallery: {e}");
    }
}
