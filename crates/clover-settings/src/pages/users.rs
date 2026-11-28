//! Contas: lista as pessoas do computador; trocar a senha e adicionar/remover contas
//! abrem o terminal com o comando à vista (precisa da senha de administrador).

use clover_system::users::valid_user_name;
use clover_ui::Ui;

use crate::Settings;

impl Settings {
    pub fn page_users(&mut self, ui: &mut Ui) {
        let me = std::env::var("USER").unwrap_or_default();
        ui.subheading("Your account");
        ui.label(&me);
        if ui.button("Change my password").clicked {
            self.run_in_terminal("passwd");
        }

        ui.subheading("Other people");
        for user in self.users.clone() {
            if user.name == me {
                continue;
            }
            ui.row(|ui| {
                if ui.button("Remove").clicked {
                    self.run_in_terminal(&format!("sudo deluser {}", user.name));
                }
                ui.label(&user.name);
                ui.label_dim(&user.full_name);
            });
        }
        ui.row(|ui| {
            ui.text_input(
                "new-user",
                &mut self.new_user,
                "New account name (for example: maria)",
            );
            if ui.accent_button("Add account").clicked {
                let name = self.new_user.trim().to_string();
                if valid_user_name(&name) {
                    self.run_in_terminal(&format!("sudo adduser {name}"));
                    self.new_user.clear();
                }
            }
        });
        ui.label_dim("Names: lowercase letters, numbers, - and _.");
    }
}
