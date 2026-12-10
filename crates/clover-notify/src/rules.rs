//! As regras do protocolo de notificações, em funções puras (testadas sem D-Bus):
//! tirar a marcação do texto, a urgência e quanto tempo o aviso fica na tela.

use std::collections::HashMap;
use std::time::Duration;

use zbus::zvariant::OwnedValue;

/// A urgência que o app pede (`hints["urgency"]`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Urgency {
    Low,
    Normal,
    /// Crítica: aparece mesmo com o Focus assist e só some quando o usuário fecha.
    Critical,
}

/// O texto sem a marcação simples que a especificação permite (`<b>`, `<i>`, `<u>`,
/// `<a href>`, `<img>`) e com as entidades (`&amp;`...) trocadas pelo caractere.
pub fn strip_markup(text: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in text.chars() {
        match c {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

/// A urgência pelo número do protocolo (0 baixa, 1 normal, 2 crítica).
pub fn urgency_from_number(number: u8) -> Urgency {
    match number {
        0 => Urgency::Low,
        2 => Urgency::Critical,
        _ => Urgency::Normal,
    }
}

/// A urgência dos `hints` (sem o campo, normal).
pub fn urgency_of(hints: &HashMap<String, OwnedValue>) -> Urgency {
    let number = hints.get("urgency").and_then(|v| u8::try_from(v).ok());
    urgency_from_number(number.unwrap_or(1))
}

/// Quanto tempo o aviso fica na tela. `expire` é o que o app pediu (milissegundos;
/// -1 = o padrão do servidor, 0 = nunca some); `default_seconds` é o
/// `notifications.timeout` do config. `None` = só some quando o usuário fecha.
pub fn timeout_for(expire: i32, default_seconds: u32, urgency: Urgency) -> Option<Duration> {
    if urgency == Urgency::Critical {
        return None;
    }
    match expire {
        0 => None,
        ms if ms > 0 => Some(Duration::from_millis(ms as u64)),
        _ => Some(Duration::from_secs(default_seconds as u64)),
    }
}

/// As ações chegam numa lista só (`["default", "Open", "reply", "Reply"]`): vira
/// pares (chave, rótulo).
pub fn action_pairs(actions: &[String]) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for pair in actions.chunks(2) {
        if let [key, label] = pair {
            out.push((key.clone(), label.clone()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    #[test]
    fn markup_is_removed() {
        assert_eq!(strip_markup("<b>Build</b> &amp; <i>test</i>"), "Build & test");
        assert_eq!(strip_markup("a &lt; b"), "a < b");
        assert_eq!(strip_markup("<a href=\"x\">link</a>"), "link");
    }

    #[test]
    fn urgency_from_hints() {
        let mut hints = HashMap::new();
        assert_eq!(urgency_of(&hints), Urgency::Normal);
        hints.insert("urgency".to_string(), OwnedValue::try_from(Value::U8(2)).unwrap());
        assert_eq!(urgency_of(&hints), Urgency::Critical);
    }

    #[test]
    fn timeouts() {
        assert_eq!(timeout_for(-1, 5, Urgency::Normal), Some(Duration::from_secs(5)));
        assert_eq!(
            timeout_for(1500, 5, Urgency::Normal),
            Some(Duration::from_millis(1500))
        );
        assert_eq!(timeout_for(0, 5, Urgency::Normal), None);
        assert_eq!(timeout_for(-1, 5, Urgency::Critical), None);
    }

    #[test]
    fn actions_in_pairs() {
        let list: Vec<String> = ["default", "Open", "reply", "Reply", "odd"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            action_pairs(&list),
            vec![
                ("default".to_string(), "Open".to_string()),
                ("reply".to_string(), "Reply".to_string())
            ]
        );
    }
}
