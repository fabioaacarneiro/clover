//! O servidor de notificações do clover (`org.freedesktop.Notifications`): os apps
//! (navegador, chat, `notify-send`...) mandam avisos por aqui, e o compositor os
//! mostra no canto da tela e na Central de Ações. Decisão D26: como a bandeja (D21),
//! usa a `zbus` na API síncrona, isolada neste crate; o compositor não fala D-Bus.
//!
//! Uso pelo compositor: `NotifyServer::start(None, |evento| ...)` serve o nome no
//! barramento da sessão; os pedidos dos apps chegam como `NotifyEvent` pela função
//! dada (numa thread da zbus) e as respostas (o usuário clicou numa ação, fechou o
//! aviso) voltam por `invoked` e `closed`, que emitem os sinais do protocolo.
//!
//! O nome só é pego se estiver livre: se outro servidor (dunst, mako...) já estiver
//! de pé, `start` devolve erro e nada muda para ele.

pub mod rules;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use zbus::blocking::Connection;
use zbus::fdo::{RequestNameFlags, RequestNameReply};
use zbus::interface;
use zbus::zvariant::OwnedValue;

pub use rules::Urgency;

const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// Uma notificação, já limpa (texto sem marcação, ações em pares).
#[derive(Clone, Debug, PartialEq)]
pub struct Notification {
    pub id: u32,
    pub app_name: String,
    /// Nome de ícone do tema ou caminho de arquivo (`app_icon` ou `image-path`).
    pub icon: String,
    pub summary: String,
    pub body: String,
    /// (chave, rótulo); a chave `default` é o clique no corpo do aviso.
    pub actions: Vec<(String, String)>,
    pub urgency: Urgency,
    /// O tempo pedido pelo app, em milissegundos (-1 = o padrão; 0 = não some).
    pub expire_timeout: i32,
}

/// O que os apps pedem.
#[derive(Clone, Debug, PartialEq)]
pub enum NotifyEvent {
    /// Notificação nova (ou a troca de uma antiga, com o mesmo `id`).
    New(Notification),
    /// O app pediu para tirar a notificação (`CloseNotification`).
    Closed(u32),
}

/// Por que uma notificação saiu (o número que vai no sinal `NotificationClosed`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloseReason {
    Expired = 1,
    Dismissed = 2,
    ByApp = 3,
}

/// O objeto servido no barramento.
struct Server {
    next_id: Arc<AtomicU32>,
    on_event: Box<dyn Fn(NotifyEvent) + Send + Sync>,
}

#[interface(name = "org.freedesktop.Notifications")]
impl Server {
    /// O pedido principal: devolve o número da notificação na hora (o desenho fica
    /// com o compositor).
    // Os 8 argumentos são os do protocolo (`Notify` no D-Bus): não dá para juntar.
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
    ) -> u32 {
        let id = if replaces_id != 0 {
            replaces_id
        } else {
            self.next_id.fetch_add(1, Ordering::SeqCst)
        };
        let image_path = hints
            .get("image-path")
            .and_then(|v| String::try_from(v.clone()).ok());
        let icon = match image_path {
            Some(path) if !path.is_empty() => path,
            _ => app_icon,
        };
        (self.on_event)(NotifyEvent::New(Notification {
            id,
            app_name,
            icon,
            summary: rules::strip_markup(&summary),
            body: rules::strip_markup(&body),
            actions: rules::action_pairs(&actions),
            urgency: rules::urgency_of(&hints),
            expire_timeout,
        }));
        id
    }

    fn close_notification(&self, id: u32) {
        (self.on_event)(NotifyEvent::Closed(id));
    }

    fn get_capabilities(&self) -> Vec<String> {
        ["body", "actions", "persistence"].map(String::from).to_vec()
    }

    fn get_server_information(&self) -> (String, String, String, String) {
        (
            "clover".to_string(),
            "Clover".to_string(),
            env!("CARGO_PKG_VERSION").to_string(),
            "1.2".to_string(),
        )
    }
}

/// O servidor ligado.
pub struct NotifyServer {
    conn: Connection,
}

impl NotifyServer {
    /// Serve o nome no barramento da sessão (ou em `address`, nos testes). Erro se não
    /// houver barramento ou se outro servidor já tiver o nome.
    pub fn start(
        address: Option<&str>,
        on_event: impl Fn(NotifyEvent) + Send + Sync + 'static,
    ) -> Result<NotifyServer, String> {
        let server = Server {
            next_id: Arc::new(AtomicU32::new(1)),
            on_event: Box::new(on_event),
        };
        let builder = match address {
            Some(address) => zbus::blocking::connection::Builder::address(address),
            None => zbus::blocking::connection::Builder::session(),
        };
        let conn = builder
            .and_then(|b| b.serve_at(PATH, server))
            .and_then(|b| b.build())
            .map_err(|e| e.to_string())?;
        // Sem fila e sem tomar o nome de quem já tem (a zbus responde "já tem dono"
        // com erro ou com `Exists`, conforme o caso).
        let reply = conn.request_name_with_flags(NAME, RequestNameFlags::DoNotQueue.into());
        match reply {
            Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => Ok(NotifyServer { conn }),
            Ok(_) | Err(zbus::Error::NameTaken) => Err("another server is running".to_string()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// O usuário escolheu a ação `key` (o clique no aviso é a ação `default`).
    pub fn invoked(&self, id: u32, key: &str) {
        let _ = self
            .conn
            .emit_signal(None::<&str>, PATH, NAME, "ActionInvoked", &(id, key));
    }

    /// A notificação saiu (tempo, fechada pelo usuário ou pelo app).
    pub fn closed(&self, id: u32, reason: CloseReason) {
        let _ = self.conn.emit_signal(
            None::<&str>,
            PATH,
            NAME,
            "NotificationClosed",
            &(id, reason as u32),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;

    /// Um `dbus-daemon` só do teste; termina junto com o teste (mesmo se ele falhar).
    struct Bus(Child);

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    /// Sobe o barramento e devolve ele e o endereço.
    fn private_bus() -> Option<(Bus, String)> {
        let mut child = Command::new("dbus-daemon")
            .args(["--session", "--nofork", "--print-address=1"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let stdout = child.stdout.take();
        let bus = Bus(child);
        let mut line = String::new();
        BufReader::new(stdout?).read_line(&mut line).ok()?;
        Some((bus, line.trim().to_string()))
    }

    fn notify(conn: &Connection, replaces: u32, summary: &str) -> u32 {
        let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
        let actions: Vec<&str> = vec!["default", "Open"];
        let reply = conn
            .call_method(
                Some(NAME),
                PATH,
                Some(NAME),
                "Notify",
                &("app", replaces, "", summary, "<b>body</b>", actions, hints, -1i32),
            )
            .unwrap();
        reply.body().deserialize::<u32>().unwrap()
    }

    #[test]
    fn notify_gives_new_numbers_and_replaces_keep_them() {
        let Some((_bus, address)) = private_bus() else {
            eprintln!("sem dbus-daemon: teste pulado");
            return;
        };
        let (sender, receiver) = mpsc::channel();
        let sender = std::sync::Mutex::new(sender);
        let _server = NotifyServer::start(Some(&address), move |event| {
            let _ = sender.lock().unwrap().send(event);
        })
        .unwrap();
        // Outro servidor no mesmo barramento não toma o nome.
        let second = NotifyServer::start(Some(&address), |_| {});
        assert_eq!(second.err().as_deref(), Some("another server is running"));

        let client = zbus::blocking::connection::Builder::address(address.as_str())
            .unwrap()
            .build()
            .unwrap();
        let first = notify(&client, 0, "One");
        let other = notify(&client, 0, "Two");
        assert_ne!(first, other);
        assert_eq!(notify(&client, first, "One again"), first);

        let NotifyEvent::New(n) = receiver.recv().unwrap() else {
            panic!("esperava New");
        };
        assert_eq!((n.summary.as_str(), n.body.as_str()), ("One", "body"));
        assert_eq!(n.actions, vec![("default".to_string(), "Open".to_string())]);
    }
}
