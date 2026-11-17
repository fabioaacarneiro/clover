//! Quebrar um texto em linhas que cabem numa largura (por palavras), para os
//! parágrafos (`ui.paragraph`). A medida do texto vem de fora: assim dá para testar
//! sem fontes.

/// As linhas de `text` que cabem em `max_w`. `\n` começa uma linha nova (`\n\n` deixa
/// uma linha vazia entre parágrafos). Uma palavra maior que a largura fica sozinha na
/// linha dela (cortada no desenho).
pub fn wrap_lines(text: &str, max_w: f32, measure: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    let mut lines = Vec::new();
    for paragraph in text.split('\n') {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if line.is_empty() || measure(&candidate) <= max_w {
                line = candidate;
            } else {
                lines.push(std::mem::take(&mut line));
                line = word.to_string();
            }
        }
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada letra mede 1.
    fn chars(text: &str) -> f32 {
        text.chars().count() as f32
    }

    #[test]
    fn quebra_por_palavras() {
        let lines = wrap_lines("one two three four", 9.0, &mut chars);
        assert_eq!(lines, ["one two", "three", "four"]);
    }

    #[test]
    fn paragrafos_e_palavra_comprida() {
        let lines = wrap_lines("a b\n\nsupercalifragilistic c", 5.0, &mut chars);
        assert_eq!(lines, ["a b", "", "supercalifragilistic", "c"]);
        assert_eq!(wrap_lines("", 5.0, &mut chars), [""]);
    }
}
