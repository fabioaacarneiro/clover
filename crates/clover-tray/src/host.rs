//! O "anfitrião" da bandeja: lê de cada item registrado o ícone, o título e o
//! estado (`org.kde.StatusNotifierItem`), e leva aos apps os cliques do painel
//! (`Activate`, `SecondaryActivate`, `ContextMenu`) e do menu (`com.canonical.dbusmenu`).
//!
//! Roda numa thread só dela, esperando trabalhos (`Job`): ler de novo os itens (algum
//! mudou, chegou ou saiu) ou um pedido do painel. Vários avisos seguidos viram uma
//! leitura só.

use std::collections::HashMap;
use std::sync::mpsc::Receiver;

use zbus::blocking::Connection;
use zbus::blocking::fdo::PropertiesProxy;
use zbus::names::InterfaceName;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};

use crate::icon::{RawPixmap, best_icon};
use crate::menu::{MenuEntry, build_entry};
use crate::watcher::{ItemAddress, Registry};
use crate::{Job, Status, TrayCommand, TrayEvent, TrayItem};

const ITEM_INTERFACE: &str = "org.kde.StatusNotifierItem";
const MENU_INTERFACE: &str = "com.canonical.dbusmenu";
/// Tamanho pedido aos ícones em pixels (o painel reduz; 32 cobre telas HiDPI).
const ICON_PX: u32 = 32;

/// O laço da thread: espera um trabalho, junta os que chegaram juntos e faz.
pub fn run(conn: Connection, items: Registry, jobs: Receiver<Job>, on_event: impl Fn(TrayEvent)) {
    // O caminho do menu de cada item (lido junto com as propriedades).
    let mut menus: HashMap<String, (ItemAddress, String)> = HashMap::new();
    while let Ok(first) = jobs.recv() {
        let mut batch = vec![first];
        batch.extend(jobs.try_iter());
        let mut refresh = false;
        for job in batch {
            match job {
                Job::Refresh => refresh = true,
                Job::Command(command) => run_command(&conn, &menus, &items, command, &on_event),
            }
        }
        if refresh {
            let list = read_items(&conn, &items, &mut menus);
            on_event(TrayEvent::Items(list));
        }
    }
}

/// Lê todos os itens. Um item que não responde mais (o app fechou) sai da lista.
fn read_items(
    conn: &Connection,
    items: &Registry,
    menus: &mut HashMap<String, (ItemAddress, String)>,
) -> Vec<TrayItem> {
    let addresses: Vec<ItemAddress> = items.lock().unwrap_or_else(|e| e.into_inner()).clone();
    let mut list = Vec::new();
    menus.clear();
    for address in addresses {
        match read_properties(conn, &address) {
            Some(props) => {
                let item = item_from_properties(&address.key(), &props);
                if let Some(path) = menu_path(&props) {
                    menus.insert(item.key.clone(), (address.clone(), path));
                }
                list.push(item);
            }
            None => {
                let mut items = items.lock().unwrap_or_else(|e| e.into_inner());
                items.retain(|a| *a != address);
            }
        }
    }
    list
}

/// Todas as propriedades de um item (`GetAll`), ou `None` se ele não responder.
fn read_properties(conn: &Connection, address: &ItemAddress) -> Option<HashMap<String, OwnedValue>> {
    let proxy = PropertiesProxy::builder(conn)
        .destination(address.service.as_str())
        .ok()?
        .path(address.path.as_str())
        .ok()?
        .build()
        .ok()?;
    let interface = InterfaceName::try_from(ITEM_INTERFACE).ok()?;
    proxy.get_all(interface).ok()
}

/// O caminho do menu (`Menu`), se o item tiver um.
fn menu_path(props: &HashMap<String, OwnedValue>) -> Option<String> {
    let value = props.get("Menu")?.try_clone().ok()?;
    let path = OwnedObjectPath::try_from(value).ok()?;
    let path = path.as_str().to_string();
    (path != "/" && !path.is_empty()).then_some(path)
}

/// Monta o item a partir das propriedades lidas. Puro: testado sem D-Bus.
pub fn item_from_properties(key: &str, props: &HashMap<String, OwnedValue>) -> TrayItem {
    let text = |name: &str| {
        let value = props.get(name).and_then(|v| v.try_clone().ok());
        value.and_then(|v| String::try_from(v).ok()).unwrap_or_default()
    };
    let flag = |name: &str| {
        let value = props.get(name).and_then(|v| v.try_clone().ok());
        value.and_then(|v| bool::try_from(v).ok()).unwrap_or(false)
    };
    let status = match text("Status").as_str() {
        "Passive" => Status::Passive,
        "NeedsAttention" => Status::NeedsAttention,
        _ => Status::Active,
    };
    let pixmaps = props.get("IconPixmap").map(raw_pixmaps).unwrap_or_default();
    let mut title = text("Title");
    if title.is_empty() {
        title = text("Id");
    }
    TrayItem {
        key: key.to_string(),
        id: text("Id"),
        tooltip: props.get("ToolTip").map(tooltip_text).unwrap_or_default(),
        title,
        status,
        icon_name: text("IconName"),
        icon_theme_path: text("IconThemePath"),
        pixmap: best_icon(&pixmaps, ICON_PX),
        menu: menu_path(props).is_some(),
        item_is_menu: flag("ItemIsMenu"),
    }
}

/// `IconPixmap` (`a(iiay)`): as imagens em pixels.
fn raw_pixmaps(value: &OwnedValue) -> Vec<RawPixmap> {
    let Value::Array(array) = &**value else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in array.iter() {
        let Value::Structure(structure) = entry else {
            continue;
        };
        let fields = structure.fields();
        let (Some(Value::I32(w)), Some(Value::I32(h)), Some(Value::Array(bytes))) =
            (fields.first(), fields.get(1), fields.get(2))
        else {
            continue;
        };
        let data: Vec<u8> = bytes.iter().filter_map(|b| u8::try_from(b).ok()).collect();
        out.push((*w, *h, data));
    }
    out
}

/// `ToolTip` (`(sa(iiay)ss)`): o título da dica (ou o texto, se não houver título).
fn tooltip_text(value: &OwnedValue) -> String {
    let Value::Structure(structure) = &**value else {
        return String::new();
    };
    let field = |i: usize| match structure.fields().get(i) {
        Some(Value::Str(s)) => s.to_string(),
        _ => String::new(),
    };
    let title = field(2);
    if title.is_empty() { field(3) } else { title }
}

/// Um pedido do painel.
fn run_command(
    conn: &Connection,
    menus: &HashMap<String, (ItemAddress, String)>,
    items: &Registry,
    command: TrayCommand,
    on_event: &impl Fn(TrayEvent),
) {
    match command {
        TrayCommand::Activate { key, x, y } => call_item(conn, items, &key, "Activate", x, y),
        TrayCommand::SecondaryActivate { key, x, y } => {
            call_item(conn, items, &key, "SecondaryActivate", x, y)
        }
        TrayCommand::ContextMenu { key, x, y } => call_item(conn, items, &key, "ContextMenu", x, y),
        TrayCommand::OpenMenu { key } => {
            if let Some((address, path)) = menus.get(&key)
                && let Some(root) = read_menu(conn, address, path)
            {
                on_event(TrayEvent::Menu { key, root });
            }
        }
        TrayCommand::MenuClicked { key, id } => {
            if let Some((address, path)) = menus.get(&key) {
                // `Event(id, "clicked", dados, hora)`: o app faz a ação da linha.
                let body = (id, "clicked", Value::I32(0), 0u32);
                let reply = conn.call_method(
                    Some(address.service.as_str()),
                    path.as_str(),
                    Some(MENU_INTERFACE),
                    "Event",
                    &body,
                );
                if let Err(e) = reply {
                    log::warn(&format!("tray menu click: {e}"));
                }
            }
        }
    }
}

/// `Activate`, `SecondaryActivate` ou `ContextMenu(x, y)` num item.
fn call_item(conn: &Connection, items: &Registry, key: &str, method: &str, x: i32, y: i32) {
    let address = {
        let items = items.lock().unwrap_or_else(|e| e.into_inner());
        items.iter().find(|a| a.key() == key).cloned()
    };
    let Some(address) = address else { return };
    let reply = conn.call_method(
        Some(address.service.as_str()),
        address.path.as_str(),
        Some(ITEM_INTERFACE),
        method,
        &(x, y),
    );
    if let Err(e) = reply {
        log::warn(&format!("tray {method}: {e}"));
    }
}

/// O menu inteiro de um item (`AboutToShow` e `GetLayout`).
fn read_menu(conn: &Connection, address: &ItemAddress, path: &str) -> Option<MenuEntry> {
    let service = Some(address.service.as_str());
    // Avisa que o menu vai abrir (alguns apps só montam o menu aí).
    let _ = conn.call_method(service, path, Some(MENU_INTERFACE), "AboutToShow", &(0i32));
    let no_properties: Vec<&str> = Vec::new();
    let reply = conn
        .call_method(
            service,
            path,
            Some(MENU_INTERFACE),
            "GetLayout",
            &(0i32, -1i32, no_properties),
        )
        .ok()?;
    type Layout = (u32, (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>));
    let (_revision, (id, props, children)) = reply.body().deserialize::<Layout>().ok()?;
    let children: Vec<&Value> = children.iter().map(|c| &**c).collect();
    Some(build_entry(id, &props, &children))
}

/// Avisos no log (a bandeja não pode derrubar o clover).
mod log {
    pub fn warn(message: &str) {
        eprintln!("clover-tray: {message}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{Array, StructureBuilder};

    fn owned(value: Value<'_>) -> OwnedValue {
        OwnedValue::try_from(value).unwrap()
    }

    #[test]
    fn propriedades_do_item() {
        let mut props = HashMap::new();
        props.insert("Id".to_string(), owned(Value::from("discord")));
        props.insert("Status".to_string(), owned(Value::from("Passive")));
        props.insert("IconName".to_string(), owned(Value::from("discord-tray")));
        props.insert("ItemIsMenu".to_string(), owned(Value::from(true)));
        let mut pixmaps = Array::new(
            &StructureBuilder::new()
                .add_field(0i32)
                .add_field(0i32)
                .add_field(Vec::<u8>::new())
                .build()
                .unwrap()
                .signature()
                .clone(),
        );
        let pixel = StructureBuilder::new()
            .add_field(1i32)
            .add_field(1i32)
            .add_field(vec![255u8, 9, 8, 7])
            .build()
            .unwrap();
        pixmaps.append(Value::Structure(pixel)).unwrap();
        props.insert("IconPixmap".to_string(), owned(Value::Array(pixmaps)));
        let item = item_from_properties(":1.4/StatusNotifierItem", &props);
        // Sem título: vale o Id.
        assert_eq!(item.title, "discord");
        assert_eq!(item.id, "discord");
        assert_eq!(item.status, Status::Passive);
        assert_eq!(item.icon_name, "discord-tray");
        assert!(item.item_is_menu && !item.menu);
        assert_eq!(item.pixmap.unwrap().rgba, [9, 8, 7, 255]);
    }
}
