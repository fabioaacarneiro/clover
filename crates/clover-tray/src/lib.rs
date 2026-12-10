//! A bandeja do painel: os ícones que os apps põem perto do relógio (Discord, Steam,
//! nm-applet, Telegram...), pelo protocolo StatusNotifierItem do D-Bus. Decisão D21:
//! é a única parte do clover com uma biblioteca de D-Bus (a `zbus`, na API síncrona,
//! mais simples de ler); o resto continua com as ferramentas de linha de comando (D17).
//!
//! Partes:
//! - `watcher.rs`: o serviço onde os apps se registram;
//! - `host.rs`: lê os itens e leva os cliques aos apps;
//! - `icon.rs`: os ícones em pixels; `menu.rs`: os menus (clique direito).
//!
//! Uso pelo compositor: `Tray::start(|evento| ...)` liga tudo em threads; os eventos
//! (`TrayEvent`) chegam pela função dada e os pedidos vão por `Tray::send`.

mod host;
pub mod icon;
pub mod menu;
pub mod watcher;

use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};

use zbus::MatchRule;
use zbus::blocking::{Connection, MessageIterator};

pub use icon::Icon;
pub use menu::MenuEntry;
use watcher::{Registry, Watcher};

/// O estado de um item: `Passive` fica escondido (como os ícones ocultos do Windows).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Active,
    Passive,
    NeedsAttention,
}

/// Um ícone da bandeja.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TrayItem {
    /// Quem é (para os pedidos): nome no barramento + caminho.
    pub key: String,
    /// O `Id` do app (`nm-applet`, `discord`): é o que vai em `panel.tray_pinned`.
    pub id: String,
    pub title: String,
    pub status: Status,
    /// Ícone do tema (`nm-signal-75`)...
    pub icon_name: String,
    /// ...que pode estar numa pasta do próprio app.
    pub icon_theme_path: String,
    /// ...ou a imagem em pixels, quando o app manda assim.
    pub pixmap: Option<Icon>,
    pub tooltip: String,
    /// Tem menu (`com.canonical.dbusmenu`).
    pub menu: bool,
    /// O clique esquerdo também abre o menu (em vez de `Activate`).
    pub item_is_menu: bool,
}

/// O que a bandeja avisa ao compositor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayEvent {
    /// A lista inteira, de novo (algum item chegou, saiu ou mudou).
    Items(Vec<TrayItem>),
    /// O menu pedido com `OpenMenu`, pronto para mostrar.
    Menu { key: String, root: MenuEntry },
}

/// O que o compositor pede (cliques no painel). `x`/`y`: onde, na tela.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TrayCommand {
    Activate {
        key: String,
        x: i32,
        y: i32,
    },
    SecondaryActivate {
        key: String,
        x: i32,
        y: i32,
    },
    /// Menu desenhado pelo próprio app (itens sem `dbusmenu`).
    ContextMenu {
        key: String,
        x: i32,
        y: i32,
    },
    OpenMenu {
        key: String,
    },
    MenuClicked {
        key: String,
        id: i32,
    },
}

/// Um trabalho para a thread da bandeja.
pub enum Job {
    /// Ler os itens de novo.
    Refresh,
    Command(TrayCommand),
}

/// A bandeja ligada.
pub struct Tray {
    jobs: Sender<Job>,
}

const WATCHER_NAME: &str = "org.kde.StatusNotifierWatcher";
const WATCHER_PATH: &str = "/StatusNotifierWatcher";

impl Tray {
    /// Liga a bandeja no barramento da sessão. `None` se não houver barramento ou se
    /// outra bandeja já estiver de pé (o nome do vigia tem um dono só).
    pub fn start(on_event: impl Fn(TrayEvent) + Send + 'static) -> Option<Tray> {
        let (jobs, receiver) = mpsc::channel();
        let items: Registry = Arc::new(Mutex::new(Vec::new()));
        let watcher = Watcher {
            items: items.clone(),
            jobs: jobs.clone(),
        };
        let conn = match connect(watcher) {
            Ok(conn) => conn,
            Err(e) => {
                eprintln!("clover-tray: no tray ({e})");
                return None;
            }
        };
        // Os apps esperam este sinal para saber que já podem se registrar.
        let _ = conn.emit_signal(
            None::<&str>,
            WATCHER_PATH,
            WATCHER_NAME,
            "StatusNotifierHostRegistered",
            &(),
        );
        listen_item_signals(conn.clone(), jobs.clone());
        listen_apps_leaving(conn.clone(), items.clone(), jobs.clone());
        std::thread::spawn(move || host::run(conn, items, receiver, on_event));
        Some(Tray { jobs })
    }

    pub fn send(&self, command: TrayCommand) {
        let _ = self.jobs.send(Job::Command(command));
    }
}

/// A conexão com o vigia servido e o nome dele reservado.
fn connect(watcher: Watcher) -> zbus::Result<Connection> {
    zbus::blocking::connection::Builder::session()?
        .serve_at(WATCHER_PATH, watcher)?
        .name(WATCHER_NAME)?
        .build()
}

/// Qualquer sinal de um item (`NewIcon`, `NewStatus`, `NewTitle`...) pede uma leitura.
fn listen_item_signals(conn: Connection, jobs: Sender<Job>) {
    std::thread::spawn(move || {
        let rule = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .interface("org.kde.StatusNotifierItem")
            .map(|b| b.build());
        let Ok(rule) = rule else { return };
        let Ok(messages) = MessageIterator::for_match_rule(rule, &conn, Some(64)) else {
            return;
        };
        for _ in messages {
            if jobs.send(Job::Refresh).is_err() {
                return;
            }
        }
    });
}

/// Um app que sai do barramento (fechou) leva os itens dele junto.
fn listen_apps_leaving(conn: Connection, items: Registry, jobs: Sender<Job>) {
    std::thread::spawn(move || {
        let Ok(dbus) = zbus::blocking::fdo::DBusProxy::new(&conn) else {
            return;
        };
        let Ok(changes) = dbus.receive_name_owner_changed() else {
            return;
        };
        for change in changes {
            let Ok(args) = change.args() else { continue };
            if args.new_owner().is_some() {
                continue;
            }
            let gone = args.name().to_string();
            let removed = {
                let mut items = items.lock().unwrap_or_else(|e| e.into_inner());
                let before = items.len();
                items.retain(|a| a.service != gone);
                items.len() != before
            };
            if removed && jobs.send(Job::Refresh).is_err() {
                return;
            }
        }
    });
}
