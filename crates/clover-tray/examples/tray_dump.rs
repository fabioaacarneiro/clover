//! Mostra o que a bandeja vê (para depurar): liga a bandeja, escreve cada evento e,
//! no primeiro item, pede o menu, clica na última linha e ativa o item.
//!
//! Uso (num barramento só para o teste): `dbus-run-session -- tray_dump`

use clover_tray::{Tray, TrayCommand, TrayEvent};

fn main() {
    let (sender, events) = std::sync::mpsc::channel();
    let Some(tray) = Tray::start(move |event| {
        let _ = sender.send(event);
    }) else {
        eprintln!("no tray");
        return;
    };
    let mut asked = false;
    for event in events {
        match event {
            TrayEvent::Items(items) => {
                for item in &items {
                    let size = item.pixmap.as_ref().map(|p| (p.width, p.height));
                    println!(
                        "item {} '{}' {:?} icon={} pixmap={size:?} menu={}",
                        item.key, item.title, item.status, item.icon_name, item.menu
                    );
                }
                if let (Some(item), false) = (items.first(), asked) {
                    asked = true;
                    tray.send(TrayCommand::OpenMenu {
                        key: item.key.clone(),
                    });
                }
            }
            TrayEvent::Menu { key, root } => {
                for entry in &root.children {
                    println!(
                        "menu {} '{}' separator={} enabled={}",
                        entry.id, entry.label, entry.separator, entry.enabled
                    );
                }
                if let Some(last) = root.children.last() {
                    tray.send(TrayCommand::MenuClicked {
                        key: key.clone(),
                        id: last.id,
                    });
                }
                tray.send(TrayCommand::Activate { key, x: 10, y: 20 });
            }
        }
    }
}
