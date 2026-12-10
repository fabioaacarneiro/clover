//! Tela de login do clover, no estilo do Windows 10 (decisão D18). Roda dentro do
//! `clover --greeter` (modo quiosque), chamado pelo greetd, que cuida da autenticação
//! (PAM) e de abrir a sessão escolhida.
//!
//! No meio: a conta (círculo com a inicial), o nome e a senha. Embaixo à esquerda:
//! outras contas e a sessão (clover ou outra instalada). Embaixo à direita: reiniciar e
//! desligar.
//!
//! Testes: `CLOVER_GREETER_FAKE=1` — contas inventadas, a senha `test` entra e nada do
//! sistema é tocado (o "login" vira uma linha em `~/greeter.log`).

mod greetd;

use std::sync::mpsc::{Receiver, channel};

use clover_apps::{DesktopEntry, data_dirs, launch_command, sessions};
use clover_system::users::{User, people};
use clover_ui::{App, Color, Key, Rect, Ui};

fn fake() -> bool {
    std::env::var_os("CLOVER_GREETER_FAKE").is_some()
}

struct Greeter {
    users: Vec<User>,
    user: usize,
    sessions: Vec<DesktopEntry>,
    session: usize,
    password: String,
    message: Option<String>,
    /// Login em andamento (o PAM pode levar uns segundos).
    pending: Option<Receiver<Result<(), String>>>,
    /// O campo da senha já recebeu o foco (na abertura e a cada troca de usuário):
    /// dá para digitar a senha direto, sem clicar no campo.
    password_focused: bool,
}

impl Greeter {
    fn new() -> Self {
        let users = if fake() {
            vec![
                User {
                    name: "maria".into(),
                    full_name: "Maria Silva".into(),
                },
                User {
                    name: "joao".into(),
                    full_name: String::new(),
                },
            ]
        } else {
            people()
        };
        let mut sessions = sessions(&data_dirs());
        if sessions.is_empty() {
            sessions.push(DesktopEntry {
                id: "clover".into(),
                name: "clover".into(),
                exec: "clover-session".into(),
                ..Default::default()
            });
        }
        Greeter {
            users,
            user: 0,
            sessions,
            session: 0,
            password: String::new(),
            message: None,
            pending: None,
            password_focused: false,
        }
    }

    fn display_name(user: &User) -> String {
        if user.full_name.is_empty() {
            user.name.clone()
        } else {
            user.full_name.clone()
        }
    }

    /// Começa o login em segundo plano.
    fn sign_in(&mut self) {
        let Some(user) = self.users.get(self.user).map(|u| u.name.clone()) else {
            return;
        };
        if self.pending.is_some() {
            return;
        }
        let password = std::mem::take(&mut self.password);
        let exec = launch_command(&self.sessions[self.session].exec);
        let command = vec!["sh".to_string(), "-c".to_string(), exec];
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let result = if fake() {
                fake_login(&user, &password, &command)
            } else {
                real_login(&user, &password, &command)
            };
            let _ = sender.send(result);
        });
        self.pending = Some(receiver);
        self.message = Some("Welcome".into());
    }

    fn power(&mut self, action: &str) {
        let ok = clover_system::run("systemctl", &[action]);
        if !ok {
            self.message = Some(format!("Cannot {action}"));
        }
    }

    /// A conta escolhida no meio da tela.
    fn center(&mut self, ui: &mut Ui) {
        let Some(user) = self.users.get(self.user).cloned() else {
            ui.label("No accounts found.");
            return;
        };
        // O círculo com a inicial (o "avatar"), centralizado na coluna.
        let area = ui.area_rect();
        let r = ui.allocate(0.0, 192.0);
        let (cx, cy) = (area.x + area.w / 2.0, r.y + 96.0);
        ui.circle(cx, cy, 96.0, 0.0, Color::hex(0x5A5A5A));
        let initial: String = user.name.chars().next().unwrap_or('?').to_uppercase().collect();
        let (w, h) = ui.measure(&initial, 72.0);
        ui.draw_text(
            &initial,
            cx - w / 2.0,
            cy - h / 2.0,
            72.0,
            Color::hex(0xFFFFFF),
            None,
        );
        ui.space(12.0);
        let name = Self::display_name(&user);
        let (w, h) = ui.measure(&name, 28.0);
        let line = ui.allocate(0.0, h);
        ui.draw_text(
            &name,
            line.x + (line.w - w) / 2.0,
            line.y,
            28.0,
            Color::hex(0xFFFFFF),
            None,
        );
        ui.space(12.0);
        let give_focus = !std::mem::replace(&mut self.password_focused, true);
        ui.row(|ui| {
            if give_focus {
                ui.focus_text("password");
            }
            ui.password_input_width(
                "password",
                &mut self.password,
                "Password",
                ui.available_width() - 48.0,
            );
            if ui.accent_button("\u{2192}").clicked {
                self.sign_in();
            }
        });
        if ui.key_pressed(Key::Enter) {
            self.sign_in();
        }
        if let Some(message) = self.message.clone() {
            let (w, _) = ui.measure(&message, 14.0);
            let line = ui.allocate(0.0, 24.0);
            ui.draw_text(
                &message,
                line.x + (line.w - w) / 2.0,
                line.y,
                14.0,
                Color::hex(0xFFFFFF),
                None,
            );
        }
    }
}

/// O login de verdade, pelo greetd.
fn real_login(user: &str, password: &str, command: &[String]) -> Result<(), String> {
    let path = std::env::var_os("GREETD_SOCK").ok_or("The login service (greetd) is not running.")?;
    let mut stream =
        std::os::unix::net::UnixStream::connect(path).map_err(|e| format!("Login service: {e}"))?;
    greetd::login(&mut stream, user, password, command)
}

/// O login dos testes: a senha `test` entra e vira uma linha em `~/greeter.log`.
fn fake_login(user: &str, password: &str, command: &[String]) -> Result<(), String> {
    if password != "test" {
        return Err("The password is incorrect. Try again.".into());
    }
    let log = std::path::PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("greeter.log");
    let line = format!("{user}: {}\n", command.join(" "));
    std::fs::write(log, line).map_err(|e| e.to_string())
}

impl App for Greeter {
    fn title(&self) -> String {
        "Sign in".into()
    }

    fn app_id(&self) -> String {
        "clover-greeter".into()
    }

    fn tick(&mut self) -> bool {
        let Some(receiver) = &self.pending else {
            return false;
        };
        match receiver.try_recv() {
            // Entrou: a tela de login fecha e o greetd abre a sessão.
            Ok(Ok(())) => std::process::exit(0),
            Ok(Err(message)) => {
                self.message = Some(message);
                self.pending = None;
                true
            }
            Err(_) => false,
        }
    }

    fn ui(&mut self, ui: &mut Ui) {
        let background = ui.theme().colors.desktop;
        ui.fill_background(background);
        let full = ui.area_rect();

        // Coluna do meio.
        let width = 320.0;
        let column = Rect::new(
            full.x + (full.w - width) / 2.0,
            full.y + full.h * 0.22,
            width,
            full.h * 0.6,
        );
        ui.region(column, |ui| self.center(ui));

        // Embaixo à esquerda: outras contas e a sessão.
        let left = Rect::new(full.x + 24.0, full.y + full.h - 220.0, 300.0, 200.0);
        let mut chosen = None;
        ui.region(left, |ui| {
            if self.users.len() > 1 {
                for (i, user) in self.users.iter().enumerate() {
                    if ui.nav_item(&Self::display_name(user), i == self.user).clicked {
                        chosen = Some(i);
                    }
                }
            }
        });
        if let Some(i) = chosen {
            self.user = i;
            self.password_focused = false;
            self.password.clear();
            self.message = None;
        }
        if self.sessions.len() > 1 {
            let picker = Rect::new(
                full.x + full.w / 2.0 - 160.0,
                full.y + full.h - 140.0,
                320.0,
                120.0,
            );
            ui.region(picker, |ui| {
                let names: Vec<String> = self.sessions.iter().map(|s| s.name.clone()).collect();
                let labels: Vec<&str> = names.iter().map(String::as_str).collect();
                ui.radio_group(&labels, &mut self.session);
            });
        }

        // Embaixo à direita: energia.
        let right = Rect::new(full.x + full.w - 260.0, full.y + full.h - 56.0, 250.0, 40.0);
        let mut action = None;
        ui.region(right, |ui| {
            ui.row(|ui| {
                if ui.button("Restart").clicked {
                    action = Some("reboot");
                }
                if ui.button("Shut down").clicked {
                    action = Some("poweroff");
                }
            });
        });
        if let Some(action) = action {
            self.power(action);
        }
    }
}

fn main() {
    if let Err(e) = clover_ui::run(Greeter::new()) {
        eprintln!("clover-greeter: {e}");
        std::process::exit(1);
    }
}
