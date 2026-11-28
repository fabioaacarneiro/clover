//! O "vigia" da bandeja (`org.kde.StatusNotifierWatcher`): o serviço do D-Bus onde
//! os apps com ícone de bandeja (Discord, Steam, nm-applet...) se registram. O clover é
//! também o "anfitrião" (quem mostra os ícones), por isso diz que há um anfitrião:
//! sem isso, os apps acham que não há bandeja e não mostram nada.
//!
//! O macro `#[interface]` da zbus monta a parte do D-Bus (como os `delegate_*` do
//! Smithay): cada `fn` vira um método, `#[zbus(property)]` uma propriedade e
//! `#[zbus(signal)]` um sinal.

use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use zbus::interface;
use zbus::message::Header;
use zbus::object_server::SignalEmitter;

use crate::Job;

/// Onde fica um item: o nome do app no barramento e o caminho do objeto.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ItemAddress {
    pub service: String,
    pub path: String,
}

impl ItemAddress {
    /// A chave do item para o painel (`:1.42/StatusNotifierItem`).
    pub fn key(&self) -> String {
        format!("{}{}", self.service, self.path)
    }
}

/// O endereço de um item a partir do que o app mandou ao se registrar: um nome
/// (`org.app` ou `:1.42`, com o caminho padrão), um nome com caminho
/// (`org.app/caminho`) ou só um caminho (`/org/ayatana/...`, o jeito do
/// libappindicator: o nome é quem mandou a mensagem).
pub fn item_address(registered: &str, sender: &str) -> ItemAddress {
    const DEFAULT_PATH: &str = "/StatusNotifierItem";
    if registered.starts_with('/') {
        return ItemAddress {
            service: sender.to_string(),
            path: registered.to_string(),
        };
    }
    match registered.split_once('/') {
        Some((service, path)) => ItemAddress {
            service: service.to_string(),
            path: format!("/{path}"),
        },
        None => ItemAddress {
            service: registered.to_string(),
            path: DEFAULT_PATH.to_string(),
        },
    }
}

/// Os itens registrados (dividido com a thread que lê os itens).
pub type Registry = Arc<Mutex<Vec<ItemAddress>>>;

pub struct Watcher {
    pub items: Registry,
    /// Avisa a thread da bandeja que a lista mudou.
    pub jobs: Sender<Job>,
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    async fn register_status_notifier_item(
        &self,
        service: &str,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
    ) {
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let address = item_address(service, &sender);
        let key = address.key();
        {
            let mut items = self.items.lock().unwrap_or_else(|e| e.into_inner());
            if !items.contains(&address) {
                items.push(address);
            }
        }
        let _ = self.jobs.send(Job::Refresh);
        let _ = Self::status_notifier_item_registered(&emitter, &key).await;
    }

    /// Outro anfitrião (não usamos: o clover é o anfitrião).
    async fn register_status_notifier_host(&self, _service: &str) {}

    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        let items = self.items.lock().unwrap_or_else(|e| e.into_inner());
        items.iter().map(ItemAddress::key).collect()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(emitter: &SignalEmitter<'_>, service: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enderecos() {
        let a = item_address("org.kde.StatusNotifierItem-12-1", ":1.5");
        assert_eq!(a.service, "org.kde.StatusNotifierItem-12-1");
        assert_eq!(a.path, "/StatusNotifierItem");
        let b = item_address("/org/ayatana/NotificationItem/nm", ":1.9");
        assert_eq!(
            (b.service.as_str(), b.path.as_str()),
            (":1.9", "/org/ayatana/NotificationItem/nm")
        );
        let c = item_address(":1.7/org/x", ":1.7");
        assert_eq!(c.key(), ":1.7/org/x");
    }
}
