//! Um ícone de bandeja de teste (para os cenários de `tools/ui-test.py`): um quadrado
//! da cor dada, com um menu ("Open", separador, "Quit"). O que o painel pede vai para
//! `~/tray.log`; "Activate" troca a cor para verde (testa o aviso `NewIcon`).
//!
//! Uso: `tray_testitem RRGGBB`

use std::collections::HashMap;
use std::io::Write;
use std::sync::Mutex;

use zbus::interface;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

const NAME: &str = "org.clover.TestItem";

/// Anota uma linha em `~/tray.log`.
fn log(line: &str) {
    let path = std::env::var("HOME").unwrap_or_default() + "/tray.log";
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{line}");
    }
}

/// Um quadrado 16×16 da cor `rgb`, em ARGB (ordem da rede).
fn square(rgb: u32) -> Vec<(i32, i32, Vec<u8>)> {
    let pixel = [255, (rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8];
    vec![(16, 16, pixel.repeat(16 * 16))]
}

struct Item {
    color: Mutex<u32>,
}

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> String {
        "ApplicationStatus".into()
    }
    #[zbus(property)]
    fn id(&self) -> String {
        "clover-test".into()
    }
    #[zbus(property)]
    fn title(&self) -> String {
        "Test item".into()
    }
    #[zbus(property)]
    fn status(&self) -> String {
        "Active".into()
    }
    #[zbus(property)]
    fn icon_name(&self) -> String {
        String::new()
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
        square(*self.color.lock().unwrap())
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> ObjectPath<'static> {
        ObjectPath::from_static_str_unchecked("/Menu")
    }

    async fn activate(&self, x: i32, y: i32, #[zbus(signal_emitter)] emitter: SignalEmitter<'_>) {
        log(&format!("activate {x} {y}"));
        *self.color.lock().unwrap() = 0x00AA00;
        let _ = Self::new_icon(&emitter).await;
    }
    fn secondary_activate(&self, x: i32, y: i32) {
        log(&format!("secondary {x} {y}"));
    }
    fn context_menu(&self, x: i32, y: i32) {
        log(&format!("context {x} {y}"));
    }

    #[zbus(signal)]
    async fn new_icon(emitter: &SignalEmitter<'_>) -> zbus::Result<()>;
}

struct Menu;

/// A resposta do `GetLayout`: (versão, (id, propriedades, filhos)).
type Layout = (u32, (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>));

/// Um nó do menu: `(id, propriedades, filhos)`.
fn node(id: i32, props: &[(&str, Value<'static>)]) -> OwnedValue {
    let props: HashMap<String, Value> = props.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
    let children: Vec<Value> = Vec::new();
    OwnedValue::try_from(Value::from((id, props, children))).unwrap()
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, _parent: i32, _depth: i32, _names: Vec<String>) -> Layout {
        let children = vec![
            node(1, &[("label", Value::from("_Open"))]),
            node(2, &[("type", Value::from("separator"))]),
            node(3, &[("label", Value::from("Quit"))]),
        ];
        (1, (0, HashMap::new(), children))
    }
    fn event(&self, id: i32, event: String, _data: OwnedValue, _time: u32) {
        log(&format!("menu {id} {event}"));
    }
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
}

fn main() -> zbus::Result<()> {
    let color = std::env::args()
        .nth(1)
        .and_then(|c| u32::from_str_radix(&c, 16).ok())
        .unwrap_or(0xAA0000);
    let conn = zbus::blocking::connection::Builder::session()?
        .name(NAME)?
        .serve_at(
            "/StatusNotifierItem",
            Item {
                color: Mutex::new(color),
            },
        )?
        .serve_at("/Menu", Menu)?
        .build()?;
    conn.call_method(
        Some("org.kde.StatusNotifierWatcher"),
        "/StatusNotifierWatcher",
        Some("org.kde.StatusNotifierWatcher"),
        "RegisterStatusNotifierItem",
        &(NAME),
    )?;
    log("registered");
    loop {
        std::thread::park();
    }
}
