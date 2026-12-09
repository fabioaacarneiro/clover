//! Cores por regra (Tools → Customize Colors, como no Explorer++): o nome dos itens
//! que casam com o padrão (e o atributo) aparece na cor da regra. A primeira regra
//! que casa vence.
//!
//! No `config.lua` (e no `settings.lua`) cada regra é um texto, para caber numa lista
//! simples: `"*.rs;*.toml = #DEA584"`, ou com atributo: `"[executable] = #6BCB77"`,
//! `"*.sh [executable] = #6BCB77"`.

use clover_ui::Color;

use crate::app::Explorer;
use crate::attributes::{Attribute, ItemFacts};
use crate::listing::Entry;
use crate::style::TEXT_COLOR;
use crate::wildcard::matches_any;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ColorRule {
    /// Padrões por curinga separados por `;` (vazio = qualquer nome).
    pub pattern: String,
    pub attribute: Attribute,
    /// A cor como `0xRRGGBB`.
    pub color: u32,
}

/// `"#DEA584"` (ou sem o `#`) → `0xDEA584`.
pub fn parse_color(text: &str) -> Option<u32> {
    let hex = text.trim().trim_start_matches('#');
    if hex.len() != 6 {
        return None;
    }
    u32::from_str_radix(hex, 16).ok()
}

/// `0xDEA584` → `"#DEA584"`.
pub fn color_text(color: u32) -> String {
    format!("#{color:06X}")
}

/// Lê uma regra (`"*.rs [link] = #DEA584"`). `None` se a cor ou o atributo estiver
/// errado.
pub fn parse_rule(text: &str) -> Option<ColorRule> {
    let (left, color) = text.rsplit_once('=')?;
    let color = parse_color(color)?;
    let left = left.trim();
    // O atributo, se houver, vem entre colchetes no fim do lado esquerdo.
    let (pattern, attribute) = match left.strip_suffix(']').and_then(|l| l.rsplit_once('[')) {
        Some((pattern, attribute)) => (pattern.trim(), Attribute::from_id(attribute)?),
        None => (left, Attribute::Any),
    };
    Some(ColorRule {
        pattern: pattern.to_string(),
        attribute,
        color,
    })
}

/// A regra como texto (o contrário de `parse_rule`).
pub fn rule_text(rule: &ColorRule) -> String {
    let mut left = rule.pattern.trim().to_string();
    if rule.attribute != Attribute::Any {
        if !left.is_empty() {
            left.push(' ');
        }
        left.push_str(&format!("[{}]", rule.attribute.id()));
    }
    format!("{left} = {}", color_text(rule.color))
}

/// As regras do config (as escritas errado ficam de fora, com um aviso no terminal).
pub fn parse_rules(texts: &[String]) -> Vec<ColorRule> {
    let mut rules = Vec::new();
    for text in texts {
        match parse_rule(text) {
            Some(rule) => rules.push(rule),
            None => eprintln!("clover-files: ignoring the color rule {text:?}"),
        }
    }
    rules
}

/// A cor do nome de um item: a da primeira regra que casa.
pub fn color_for(rules: &[ColorRule], name: &str, facts: &ItemFacts) -> Option<u32> {
    for rule in rules {
        let name_ok = rule.pattern.trim().is_empty() || matches_any(&rule.pattern, name, false);
        if name_ok && rule.attribute.matches(facts) {
            return Some(rule.color);
        }
    }
    None
}

impl Explorer {
    /// A cor do nome de um item na lista (branco se nenhuma regra casa).
    pub fn name_color(&self, entry: &Entry) -> Color {
        match color_for(&self.color_rules, &entry.name, &ItemFacts::of_entry(entry)) {
            Some(color) => Color::hex(color),
            None => TEXT_COLOR,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regras_vao_e_voltam() {
        let rule = parse_rule("*.rs;*.toml = #dea584").unwrap();
        assert_eq!(rule.pattern, "*.rs;*.toml");
        assert_eq!(rule.attribute, Attribute::Any);
        assert_eq!(rule.color, 0xDEA584);
        assert_eq!(rule_text(&rule), "*.rs;*.toml = #DEA584");
        let only_attribute = parse_rule("[executable] = #6BCB77").unwrap();
        assert_eq!(only_attribute.pattern, "");
        assert_eq!(only_attribute.attribute, Attribute::Executable);
        assert_eq!(rule_text(&only_attribute), "[executable] = #6BCB77");
        let both = parse_rule("*.sh [link]=6BCB77").unwrap();
        assert_eq!(rule_text(&both), "*.sh [link] = #6BCB77");
        assert_eq!(parse_rule(&rule_text(&both)), Some(both));
        // Cor ou atributo errados: fora.
        assert_eq!(parse_rule("*.rs = red"), None);
        assert_eq!(parse_rule("*.rs [system] = #FFFFFF"), None);
        assert_eq!(parse_rule("*.rs"), None);
    }

    #[test]
    fn primeira_regra_que_casa_vence() {
        let texts = vec![
            "[folder] = #FFD700".to_string(),
            "*.RS = #DEA584".to_string(),
            "errada".to_string(),
            "[executable] = #00FF00".to_string(),
        ];
        let rules = parse_rules(&texts);
        assert_eq!(rules.len(), 3);
        let file = ItemFacts::default();
        let folder = ItemFacts {
            is_dir: true,
            ..ItemFacts::default()
        };
        let program = ItemFacts {
            executable: true,
            ..ItemFacts::default()
        };
        assert_eq!(color_for(&rules, "main.rs", &file), Some(0xDEA584));
        assert_eq!(color_for(&rules, "src.rs", &folder), Some(0xFFD700));
        assert_eq!(color_for(&rules, "run", &program), Some(0x00FF00));
        assert_eq!(color_for(&rules, "notes.txt", &file), None);
    }
}
