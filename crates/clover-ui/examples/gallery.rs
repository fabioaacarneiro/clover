//! Mostra todos os widgets (conferência visual).
//! Uso (dentro do clover): cargo run -p clover-ui --example gallery

use clover_ui::{App, MenuItem, MenuState, Rect, Ui};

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
    menu: MenuState,
    /// Opção ligada pelo menu View (o quadrado azul aparece na página).
    big_icons: bool,
    dialog_open: bool,
}

impl App for Gallery {
    fn title(&self) -> String {
        "Widget gallery".into()
    }

    fn app_id(&self) -> String {
        "clover-ui-gallery".into()
    }

    fn ui(&mut self, ui: &mut Ui) {
        let pages = ["Controls", "Lists", "Choosers", "Menus"];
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
        } else if self.page == 3 {
            self.menus(ui);
        } else {
            ui.scroll_area("items", 0.0, |ui| {
                for i in 0..40 {
                    ui.list_item(&format!("Item number {i}"), i == 3);
                }
            });
        }
        // Por último, por cima de tudo: a caixa de diálogo e o menu aberto.
        if self.dialog_open
            && ui.dialog("About", 360.0, 160.0, |ui| {
                ui.label("A dialog inside the window.")
            })
        {
            self.dialog_open = false;
        }
        match self.menu.show(ui).as_deref() {
            Some("view.big_icons") => self.big_icons = !self.big_icons,
            Some("help.about") => self.dialog_open = true,
            _ => {}
        }
    }
}

impl Gallery {
    /// Barra de menus, menu de contexto (botão direito na caixa) e caixa de diálogo.
    fn menus(&mut self, ui: &mut Ui) {
        let view = vec![
            MenuItem::action("view.big_icons", "Large icons").checked(self.big_icons),
            MenuItem::separator(),
            MenuItem::submenu(
                "Sort by",
                vec![
                    MenuItem::action("sort.name", "Name").checked(true),
                    MenuItem::action("sort.size", "Size"),
                ],
            ),
            MenuItem::action("view.refresh", "Refresh").shortcut("F5"),
        ];
        let help = vec![MenuItem::action("help.about", "About")];
        self.menu.bar(ui, &[("View", view), ("Help", help)]);
        ui.space(16.0);
        let area = ui.allocate(300.0, 120.0);
        let border = ui.theme().colors.control_border;
        ui.stroke(area, 1.0, border);
        let text = ui.theme().colors.text_dim;
        ui.draw_text_in("Right-click here", area, area.x + 16.0, 14.0, text);
        if ui.right_clicked(area)
            && let Some((x, y)) = ui.pointer_in_window()
        {
            let items = vec![
                MenuItem::action("view.big_icons", "Large icons").checked(self.big_icons),
                MenuItem::action("help.about", "About"),
            ];
            self.menu.open_at(x, y, items);
        }
        if self.big_icons {
            let accent = ui.theme().colors.accent;
            ui.fill(Rect::new(area.x + area.w + 16.0, area.y, 40.0, 40.0), accent);
        }
    }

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
