//! O agente do polkit da sessão (decisão D22): registra-se no serviço do polkit (D-Bus
//! do sistema) e, a cada pedido de senha, abre a janela `clover-polkit-dialog` e espera
//! a resposta. O clover inicia este programa na sessão de verdade.
//!
//! Para os testes: `CLOVER_POLKIT_BUS=session` usa o D-Bus da sessão (o do cenário), com
//! o nome `org.clover.PolkitAgent`, sem se registrar (não há serviço do polkit ali); os
//! pedidos chegam por `gdbus call`, como chegariam do polkit.

use std::collections::HashMap;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};

use clover_polkit::request::Request;
use clover_polkit::users::{Identity, usernames_from_system};
use zbus::blocking::Connection;
use zbus::interface;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

const AGENT_PATH: &str = "/org/clover/PolkitAgent";
const TEST_NAME: &str = "org.clover.PolkitAgent";

/// As janelas abertas, por bilhete (para fechar se o polkit cancelar).
type Running = Arc<Mutex<HashMap<String, u32>>>;

struct Agent {
    running: Running,
}

#[interface(name = "org.freedesktop.PolicyKit1.AuthenticationAgent")]
impl Agent {
    /// O polkit pede uma senha. Só responde quando a janela terminar: sucesso se a
    /// senha foi aceita (o `polkit-agent-helper-1` já avisou o polkit), erro se o
    /// usuário desistiu.
    async fn begin_authentication(
        &self,
        action_id: String,
        message: String,
        _icon_name: String,
        details: HashMap<String, String>,
        cookie: String,
        identities: Vec<(String, HashMap<String, OwnedValue>)>,
    ) -> zbus::fdo::Result<()> {
        let identities: Vec<Identity> = identities.iter().filter_map(identity).collect();
        let request = Request {
            message,
            action_id,
            command_line: details.get("command_line").cloned().unwrap_or_default(),
            cookie,
            users: usernames_from_system(&identities),
        };
        if request.users.is_empty() {
            return Err(zbus::fdo::Error::Failed("no user can authenticate".into()));
        }
        let running = self.running.clone();
        let accepted = blocking::unblock(move || run_dialog(&request, &running)).await;
        match accepted {
            Ok(true) => Ok(()),
            Ok(false) => Err(zbus::fdo::Error::Failed("cancelled by the user".into())),
            Err(e) => Err(zbus::fdo::Error::Failed(format!("cannot open the dialog: {e}"))),
        }
    }

    /// O polkit desistiu do pedido (o programa que pediu fechou, por exemplo).
    async fn cancel_authentication(&self, cookie: String) {
        let pid = self
            .running
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&cookie);
        if let Some(pid) = pid {
            let _ = Command::new("kill").arg(pid.to_string()).status();
        }
    }
}

/// Uma identidade do polkit: `("unix-user", {"uid": 1000})` ou `("unix-group",
/// {"gid": 27})`.
fn identity((kind, details): &(String, HashMap<String, OwnedValue>)) -> Option<Identity> {
    let number = |key: &str| details.get(key).and_then(|v| u32::try_from(v).ok());
    match kind.as_str() {
        "unix-user" => number("uid").map(Identity::User),
        "unix-group" => number("gid").map(Identity::Group),
        _ => None,
    }
}

/// Abre a janela, passa o pedido pela entrada dela e espera. `true` = senha aceita.
fn run_dialog(request: &Request, running: &Mutex<HashMap<String, u32>>) -> std::io::Result<bool> {
    let mut child = Command::new(dialog_program()).stdin(Stdio::piped()).spawn()?;
    running
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(request.cookie.clone(), child.id());
    if let Some(mut input) = child.stdin.take() {
        input.write_all(request.encode().as_bytes())?;
    }
    let status = child.wait()?;
    running
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&request.cookie);
    Ok(status.success())
}

/// A janela: ao lado deste programa (instalado ou compilado), senão pelo `PATH`.
fn dialog_program() -> PathBuf {
    let beside = std::env::current_exe().map(|exe| exe.with_file_name("clover-polkit-dialog"));
    match beside {
        Ok(path) if path.exists() => path,
        _ => PathBuf::from("clover-polkit-dialog"),
    }
}

/// A sessão de login deste programa (o polkit registra um agente por sessão).
fn session_id(conn: &Connection) -> zbus::Result<String> {
    if let Ok(id) = std::env::var("XDG_SESSION_ID")
        && !id.is_empty()
    {
        return Ok(id);
    }
    let reply = conn.call_method(
        Some("org.freedesktop.login1"),
        "/org/freedesktop/login1",
        Some("org.freedesktop.login1.Manager"),
        "GetSessionByPID",
        &(std::process::id()),
    )?;
    let path: OwnedObjectPath = reply.body().deserialize()?;
    let reply = conn.call_method(
        Some("org.freedesktop.login1"),
        path.as_str(),
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &("org.freedesktop.login1.Session", "Id"),
    )?;
    let value: OwnedValue = reply.body().deserialize()?;
    String::try_from(value).map_err(zbus::Error::from)
}

/// Avisa o polkit que este é o agente da sessão.
fn register(conn: &Connection) -> zbus::Result<()> {
    let mut details: HashMap<&str, Value> = HashMap::new();
    details.insert("session-id", Value::from(session_id(conn)?));
    let subject = ("unix-session", details);
    conn.call_method(
        Some("org.freedesktop.PolicyKit1"),
        "/org/freedesktop/PolicyKit1/Authority",
        Some("org.freedesktop.PolicyKit1.Authority"),
        "RegisterAuthenticationAgent",
        &(subject, "en_US.UTF-8", AGENT_PATH),
    )?;
    Ok(())
}

fn start() -> zbus::Result<Connection> {
    let agent = Agent {
        running: Arc::new(Mutex::new(HashMap::new())),
    };
    let test_bus = std::env::var("CLOVER_POLKIT_BUS").is_ok_and(|b| b == "session");
    if test_bus {
        return zbus::blocking::connection::Builder::session()?
            .serve_at(AGENT_PATH, agent)?
            .name(TEST_NAME)?
            .build();
    }
    let conn = zbus::blocking::connection::Builder::system()?
        .serve_at(AGENT_PATH, agent)?
        .build()?;
    register(&conn)?;
    Ok(conn)
}

fn main() {
    let _conn = match start() {
        Ok(conn) => conn,
        Err(e) => {
            // Outro agente já registrado, sem polkit, sem D-Bus do sistema...
            eprintln!("clover-polkit-agent: {e}");
            std::process::exit(1);
        }
    };
    eprintln!("clover-polkit-agent: ready");
    loop {
        std::thread::park();
    }
}
