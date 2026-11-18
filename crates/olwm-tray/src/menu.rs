//! Os menus dos itens da bandeja (o clique direito), pelo protocolo
//! `com.canonical.dbusmenu`: o app descreve o menu como uma árvore; cada nó é
//! `(id, propriedades, filhos)`. Aqui a árvore vira `MenuEntry`, que o painel desenha.

use std::collections::HashMap;

use zbus::zvariant::{OwnedValue, Structure, Value};

/// Uma linha do menu.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuEntry {
    /// O número que o app usa para saber qual foi clicada.
    pub id: i32,
    /// O texto, já sem o `_` dos atalhos de teclado (`_Quit` → `Quit`).
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    /// Caixa de marcar ou rádio: `Some(marcado)`.
    pub checked: Option<bool>,
    /// Um submenu (abre ao clicar).
    pub children: Vec<MenuEntry>,
}

/// O texto sem os `_` de atalho (`__` vira um `_` de verdade).
pub fn clean_label(label: &str) -> String {
    let mut out = String::new();
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '_' {
            if chars.peek() == Some(&'_') {
                chars.next();
                out.push('_');
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// Lê um nó `(ia{sv}av)` da árvore. Os que o app esconde (`visible = false`) saem.
pub fn parse_node(value: &Value) -> Option<MenuEntry> {
    let Value::Structure(structure) = value else {
        return None;
    };
    parse_structure(structure)
}

fn parse_structure(structure: &Structure) -> Option<MenuEntry> {
    let fields = structure.fields();
    let id = match fields.first()? {
        Value::I32(id) => *id,
        _ => return None,
    };
    let props = properties(fields.get(1)?);
    let mut children = Vec::new();
    if let Some(Value::Array(list)) = fields.get(2) {
        children.extend(list.iter());
    }
    Some(build_entry(id, &props, &children))
}

/// Monta uma linha a partir do número, das propriedades e dos filhos (cada filho é um
/// nó, dentro ou não de um variant). Os filhos escondidos (`visible = false`) saem.
pub fn build_entry(id: i32, props: &HashMap<String, OwnedValue>, children: &[&Value]) -> MenuEntry {
    let text = |key: &str| {
        let value = props.get(key).and_then(|v| v.try_clone().ok());
        value.and_then(|v| String::try_from(v).ok())
    };
    let flag = |key: &str, default: bool| {
        let value = props.get(key).and_then(|v| v.try_clone().ok());
        value.and_then(|v| bool::try_from(v).ok()).unwrap_or(default)
    };
    let checked = match text("toggle-type").as_deref() {
        Some("checkmark") | Some("radio") => {
            let value = props.get("toggle-state").and_then(|v| v.try_clone().ok());
            Some(value.and_then(|v| i32::try_from(v).ok()) == Some(1))
        }
        _ => None,
    };
    let mut entries = Vec::new();
    for child in children {
        let inner = unwrap_variant(child);
        if let Some(entry) = parse_node(inner)
            && flag_visible(inner)
        {
            entries.push(entry);
        }
    }
    MenuEntry {
        id,
        label: clean_label(&text("label").unwrap_or_default()),
        enabled: flag("enabled", true),
        separator: text("type").as_deref() == Some("separator"),
        checked,
        children: entries,
    }
}

/// O nó aparece (o padrão é aparecer).
fn flag_visible(value: &Value) -> bool {
    let Value::Structure(structure) = value else {
        return false;
    };
    let props = structure.fields().get(1).map(properties).unwrap_or_default();
    let visible = props.get("visible").and_then(|v| bool::try_from(v.clone()).ok());
    visible.unwrap_or(true)
}

/// Tira as camadas de variant (`v` dentro de `v`...) até o valor de verdade.
fn unwrap_variant<'a>(value: &'a Value<'a>) -> &'a Value<'a> {
    match value {
        Value::Value(inner) => unwrap_variant(inner),
        other => other,
    }
}

/// O dicionário `a{sv}` de propriedades.
fn properties(value: &Value) -> HashMap<String, OwnedValue> {
    let Value::Dict(dict) = value else {
        return HashMap::new();
    };
    let mut out = HashMap::new();
    for (key, value) in dict.iter() {
        let Value::Str(key) = key else {
            continue;
        };
        let Ok(copy) = unwrap_variant(value).try_clone() else {
            continue;
        };
        if let Ok(owned) = OwnedValue::try_from(copy) {
            out.insert(key.to_string(), owned);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::{Array, Dict, Signature};

    /// Um nó `(ia{sv}av)` montado à mão.
    fn node(id: i32, props: &[(&str, Value<'static>)], children: Vec<Value<'static>>) -> Value<'static> {
        let mut dict = Dict::new(&Signature::Str, &Signature::Variant);
        for (key, value) in props {
            dict.add(key.to_string(), Value::Value(Box::new(value.clone())))
                .unwrap();
        }
        let mut array = Array::new(&Signature::Variant);
        for child in children {
            array.append(Value::Value(Box::new(child))).unwrap();
        }
        Value::Structure(
            zbus::zvariant::StructureBuilder::new()
                .add_field(id)
                .append_field(Value::Dict(dict))
                .append_field(Value::Array(array))
                .build()
                .unwrap(),
        )
    }

    #[test]
    fn rotulos() {
        assert_eq!(clean_label("_Quit"), "Quit");
        assert_eq!(clean_label("Save __as"), "Save _as");
    }

    #[test]
    fn arvore_do_menu() {
        let tree = node(
            0,
            &[],
            vec![
                node(1, &[("label", Value::from("_Open"))], vec![]),
                node(2, &[("type", Value::from("separator"))], vec![]),
                node(
                    3,
                    &[("label", Value::from("Hidden")), ("visible", Value::from(false))],
                    vec![],
                ),
                node(
                    4,
                    &[
                        ("label", Value::from("Mute")),
                        ("toggle-type", Value::from("checkmark")),
                        ("toggle-state", Value::from(1)),
                    ],
                    vec![],
                ),
                node(
                    5,
                    &[("label", Value::from("Quit")), ("enabled", Value::from(false))],
                    vec![],
                ),
            ],
        );
        let root = parse_node(&tree).unwrap();
        let labels: Vec<&str> = root.children.iter().map(|c| c.label.as_str()).collect();
        assert_eq!(labels, ["Open", "", "Mute", "Quit"]);
        assert!(root.children[1].separator);
        assert_eq!(root.children[2].checked, Some(true));
        assert!(!root.children[3].enabled);
        assert_eq!(root.children[0].id, 1);
    }
}
