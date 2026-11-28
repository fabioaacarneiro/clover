//! O arquivo das Configurações: `~/.config/clover/settings.lua` (decisão D15).
//!
//! O app de Configurações grava aqui as escolhas, como uma tabela Lua escrita por
//! programa. O clover lê: padrões → `settings.lua` → `config.lua` (o arquivo do usuário
//! vence). Os valores são guardados por "caminho": `input.mouse.natural_scroll`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use mlua::{Lua, Table, Value};

/// Um valor das Configurações.
#[derive(Clone, Debug, PartialEq)]
pub enum SettingValue {
    Bool(bool),
    Number(f64),
    Text(String),
    List(Vec<String>),
}

/// Todas as escolhas, por caminho (`input.mouse.natural_scroll` → `true`).
pub type Settings = BTreeMap<String, SettingValue>;

/// O `settings.lua` fica ao lado do `config.lua`.
pub fn settings_path(config_path: &Path) -> PathBuf {
    config_path.with_file_name("settings.lua")
}

/// Texto Lua seguro entre aspas.
fn quote(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

fn value_to_lua(v: &SettingValue) -> String {
    match v {
        SettingValue::Bool(b) => b.to_string(),
        SettingValue::Number(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
        SettingValue::Number(n) => format!("{n}"),
        SettingValue::Text(t) => quote(t),
        SettingValue::List(items) => {
            let inner: Vec<String> = items.iter().map(|i| quote(i)).collect();
            format!("{{ {} }}", inner.join(", "))
        }
    }
}

/// Um nó da árvore montada a partir dos caminhos.
#[derive(Default)]
struct Node {
    value: Option<SettingValue>,
    children: BTreeMap<String, Node>,
}

fn write_node(node: &Node, indent: usize, out: &mut String) {
    let pad = "  ".repeat(indent);
    for (key, child) in &node.children {
        // Chaves com caracteres especiais (ex.: nomes de monitor `HDMI-A-1`) vão entre colchetes.
        let simple = key.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
            && !key.starts_with(|c: char| c.is_ascii_digit());
        let lua_key = if simple {
            key.clone()
        } else {
            format!("[{}]", quote(key))
        };
        match &child.value {
            Some(v) => out.push_str(&format!("{pad}{lua_key} = {},\n", value_to_lua(v))),
            None => {
                out.push_str(&format!("{pad}{lua_key} = {{\n"));
                write_node(child, indent + 1, out);
                out.push_str(&format!("{pad}}},\n"));
            }
        }
    }
}

/// O texto do `settings.lua` para estas escolhas.
pub fn to_lua(settings: &Settings) -> String {
    let mut root = Node::default();
    for (path, value) in settings {
        let mut node = &mut root;
        for part in path.split('.') {
            node = node.children.entry(part.to_string()).or_default();
        }
        node.value = Some(value.clone());
    }
    let mut out = String::from(
        "-- Written by the clover Settings app. Edit config.lua instead: it wins over this file.\nreturn {\n",
    );
    write_node(&root, 1, &mut out);
    out.push_str("}\n");
    out
}

/// Uma tabela Lua "vira" caminhos: listas (1, 2, 3...) são valores; tabelas com
/// nomes são entradas.
fn flatten(table: &Table, prefix: &str, out: &mut Settings) {
    let is_list = table.raw_len() > 0;
    if is_list {
        let items: Vec<String> = table
            .clone()
            .sequence_values::<String>()
            .filter_map(Result::ok)
            .collect();
        out.insert(prefix.to_string(), SettingValue::List(items));
        return;
    }
    for pair in table.clone().pairs::<String, Value>() {
        let Ok((key, value)) = pair else { continue };
        let path = if prefix.is_empty() {
            key
        } else {
            format!("{prefix}.{key}")
        };
        match value {
            Value::Boolean(b) => {
                out.insert(path, SettingValue::Bool(b));
            }
            Value::Integer(i) => {
                out.insert(path, SettingValue::Number(i as f64));
            }
            Value::Number(n) => {
                out.insert(path, SettingValue::Number(n));
            }
            Value::String(s) => {
                out.insert(path, SettingValue::Text(s.to_string_lossy()));
            }
            Value::Table(t) => flatten(&t, &path, out),
            _ => {}
        }
    }
}

/// Lê um arquivo Lua (o `settings.lua` ou o `config.lua`) como caminhos e valores.
/// Arquivo ausente ou com erro: vazio.
pub fn read_file(path: &Path) -> Settings {
    let Ok(src) = std::fs::read_to_string(path) else {
        return Settings::new();
    };
    let lua = Lua::new();
    let Ok(Value::Table(table)) = lua.load(&src).eval::<Value>() else {
        return Settings::new();
    };
    let mut out = Settings::new();
    flatten(&table, "", &mut out);
    out
}

/// Os caminhos que o `config.lua` define (as Configurações não conseguem mudá-los).
pub fn fixed_by_config(config_path: &Path) -> BTreeSet<String> {
    read_file(config_path).into_keys().collect()
}

/// Grava o `settings.lua` (num arquivo temporário e renomeia: nunca fica pela metade).
pub fn write_file(path: &Path, settings: &Settings) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("lua.tmp");
    std::fs::write(&tmp, to_lua(settings))?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        let mut s = Settings::new();
        s.insert("input.mouse.natural_scroll".into(), SettingValue::Bool(true));
        s.insert("input.mouse.speed".into(), SettingValue::Number(0.5));
        s.insert("tiling.gaps_inner".into(), SettingValue::Number(8.0));
        s.insert("wallpaper.path".into(), SettingValue::Text("/a \"b\".png".into()));
        s.insert(
            "wallpaper.outputs.HDMI-A-1.fit".into(),
            SettingValue::Text("center".into()),
        );
        s.insert(
            "autostart".into(),
            SettingValue::List(vec!["nm-applet".into(), "x y".into()]),
        );
        let text = to_lua(&s);
        assert!(text.contains("gaps_inner = 8,"), "{text}");
        assert!(text.contains("[\"HDMI-A-1\"]"), "{text}");
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("settings.lua");
        write_file(&path, &s).unwrap();
        assert_eq!(read_file(&path), s);
    }

    #[test]
    fn paths() {
        assert_eq!(
            settings_path(Path::new("/h/.config/clover/config.lua")),
            PathBuf::from("/h/.config/clover/settings.lua")
        );
        assert!(read_file(Path::new("/nonexistent/x.lua")).is_empty());
    }
}
