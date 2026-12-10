//! O nome embaixo do ícone em até 2 linhas, como no Windows: quebra entre palavras
//! quando dá; uma palavra comprida demais é cortada no meio; o que não couber na
//! segunda linha termina em "..." (quem desenha corta). Só contas (testado): a
//! largura de cada texto vem de `measure`.

/// As linhas do nome (1 ou 2) que cabem em `max_w`.
pub fn label_lines(text: &str, max_w: f32, measure: &mut dyn FnMut(&str) -> f32) -> Vec<String> {
    if measure(text) <= max_w {
        return vec![text.to_string()];
    }
    let first = first_line(text, max_w, measure);
    let rest = text[first.len()..].trim_start().to_string();
    if rest.is_empty() {
        return vec![first];
    }
    vec![first.trim_end().to_string(), rest]
}

/// A maior parte do começo de `text` que cabe: até o último espaço que cabe; sem
/// espaço que caiba, letra por letra.
fn first_line(text: &str, max_w: f32, measure: &mut dyn FnMut(&str) -> f32) -> String {
    let mut best_at_space = None;
    let mut best_at_char = 0;
    for (index, c) in text.char_indices() {
        // Um espaço: tudo antes dele já coube (é o fim de uma palavra).
        if c == ' ' && index > 0 {
            best_at_space = Some(index);
        }
        let end = index + c.len_utf8();
        if measure(&text[..end]) > max_w {
            break;
        }
        best_at_char = end;
    }
    // Pelo menos uma letra por linha (senão a linha nunca anda).
    let first_char_len = text.chars().next().map_or(0, char::len_utf8);
    let end = best_at_space.unwrap_or(best_at_char).max(first_char_len);
    text[..end].to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cada letra tem 10 pontos.
    fn lines(text: &str, max_w: f32) -> Vec<String> {
        label_lines(text, max_w, &mut |t: &str| t.chars().count() as f32 * 10.0)
    }

    #[test]
    fn curto_numa_linha() {
        assert_eq!(lines("notes.txt", 100.0), ["notes.txt"]);
    }

    #[test]
    fn quebra_entre_palavras() {
        assert_eq!(lines("New folder (2)", 100.0), ["New folder", "(2)"]);
    }

    #[test]
    fn palavra_comprida_cortada_no_meio() {
        assert_eq!(lines("abcdefghijklmnop", 50.0), ["abcde", "fghijklmnop"]);
    }

    #[test]
    fn segunda_linha_fica_inteira_para_quem_desenha_cortar() {
        let got = lines("one two three four five six", 80.0);
        assert_eq!(got[0], "one two");
        assert_eq!(got[1], "three four five six");
    }
}
