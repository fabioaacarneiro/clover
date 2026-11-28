//! A janela que pede a senha de administrador (aberta pelo `clover-polkit-agent`; o
//! pedido chega pela entrada padrão). Termina com código 0 quando a senha é aceita e
//! 1 quando o usuário desiste (No, Esc ou fechar a janela).
//!
//! A senha vai direto para o `polkit-agent-helper-1` (numa thread, a janela segue
//! respondendo); errou, a janela avisa e deixa tentar de novo.

use std::io::Read;
use std::sync::mpsc::{Receiver, channel};

use clover_polkit::helper::{authenticate, helper_command};
use clover_polkit::request::Request;
use clover_ui::{App, Key, Ui, Waker};

struct Dialog {
    request: Request,
    /// O usuário escolhido (em `request.users`).
    user: usize,
    password: String,
    error: Option<String>,
    /// A conferência em andamento (a resposta chega por aqui).
    checking: Option<Receiver<Result<(), String>>>,
    focused: bool,
    waker: Option<Waker>,
}

impl Dialog {
    /// "Yes": confere a senha numa thread.
    fn confirm(&mut self) {
        if self.checking.is_some() || self.password.is_empty() {
            return;
        }
        let Some(command) = helper_command() else {
            self.error = Some("polkit-agent-helper-1 was not found".into());
            return;
        };
        let user = self.request.users[self.user].clone();
        let cookie = self.request.cookie.clone();
        let password = std::mem::take(&mut self.password);
        let waker = self.waker.clone();
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let _ = sender.send(authenticate(&command, &user, &cookie, &password));
            if let Some(waker) = waker {
                waker.wake();
            }
        });
        self.error = None;
        self.checking = Some(receiver);
    }

    fn details(&mut self, ui: &mut Ui) {
        if !self.request.command_line.is_empty() {
            ui.label_dim(&format!("Command: {}", self.request.command_line));
        }
        ui.label_dim(&format!("Action: {}", self.request.action_id));
    }

    /// O usuário: menu suspenso quando há mais de um.
    fn user_choice(&mut self, ui: &mut Ui) {
        if self.request.users.len() > 1 {
            let users = self.request.users.clone();
            ui.dropdown("user", &users, &mut self.user);
        } else {
            ui.label(&format!("User: {}", self.request.users[0]));
        }
    }
}

impl App for Dialog {
    fn title(&self) -> String {
        "Authentication required".into()
    }

    fn app_id(&self) -> String {
        "clover-polkit-dialog".into()
    }

    fn size(&self) -> (u32, u32) {
        (520, 360)
    }

    fn set_waker(&mut self, waker: Waker) {
        self.waker = Some(waker);
    }

    /// A resposta da conferência: aceita → termina; recusada → mostra o erro.
    fn tick(&mut self) -> bool {
        let Some(answer) = self.checking.as_ref().and_then(|r| r.try_recv().ok()) else {
            return false;
        };
        self.checking = None;
        match answer {
            Ok(()) => std::process::exit(0),
            Err(message) => self.error = Some(message),
        }
        true
    }

    fn ui(&mut self, ui: &mut Ui) {
        if ui.key_pressed(Key::Escape) {
            std::process::exit(1);
        }
        if ui.key_pressed(Key::Enter) {
            self.confirm();
        }
        ui.padding(24.0);
        ui.subheading("Do you want to allow this action?");
        ui.paragraph(&self.request.message.clone());
        self.details(ui);
        ui.space(8.0);
        self.user_choice(ui);
        if !self.focused {
            ui.focus_text("password");
            self.focused = true;
        }
        ui.password_input_width("password", &mut self.password, "Password", 300.0);
        if self.checking.is_some() {
            ui.label_dim("Checking...");
        } else if let Some(error) = self.error.clone() {
            ui.label(&error);
        }
        let mut yes = false;
        let mut no = false;
        ui.row(|ui| {
            yes = ui.accent_button("Yes").clicked;
            no = ui.button("No").clicked;
        });
        if yes {
            self.confirm();
        }
        if no {
            std::process::exit(1);
        }
    }
}

fn main() {
    let mut input = String::new();
    let _ = std::io::stdin().read_to_string(&mut input);
    let Some(request) = Request::decode(&input) else {
        eprintln!("clover-polkit-dialog: invalid request on stdin");
        std::process::exit(2);
    };
    let dialog = Dialog {
        request,
        user: 0,
        password: String::new(),
        error: None,
        checking: None,
        focused: false,
        waker: None,
    };
    if let Err(e) = clover_ui::run(dialog) {
        eprintln!("clover-polkit-dialog: {e}");
    }
    // Janela fechada sem confirmar.
    std::process::exit(1);
}
