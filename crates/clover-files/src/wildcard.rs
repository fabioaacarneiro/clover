//! Nomes por curinga, como no Explorer++ (Wildcard Select, Filter): `*` vale
//! qualquer trecho (até vazio), `?` vale uma letra. Vários padrões separados por `;`
//! (`*.jpg;*.png`): vale se qualquer um casar.

/// O nome casa com algum dos padrões de `patterns`.
pub fn matches_any(patterns: &str, name: &str, case_sensitive: bool) -> bool {
    patterns
        .split(';')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .any(|pattern| matches(pattern, name, case_sensitive))
}

/// O nome casa com um padrão.
pub fn matches(pattern: &str, name: &str, case_sensitive: bool) -> bool {
    let (pattern, name) = if case_sensitive {
        (pattern.to_string(), name.to_string())
    } else {
        (pattern.to_lowercase(), name.to_lowercase())
    };
    let pattern: Vec<char> = pattern.chars().collect();
    let name: Vec<char> = name.chars().collect();
    matches_from(&pattern, &name)
}

/// Compara letra a letra. No `*`, guarda onde estava e tenta engolir cada vez mais
/// letras do nome (sem recursão: o jeito clássico com "voltar ao último `*`").
fn matches_from(pattern: &[char], name: &[char]) -> bool {
    let (mut p, mut n) = (0, 0);
    // Último `*` visto: (posição no padrão, posição no nome quando ele apareceu).
    let mut star: Option<(usize, usize)> = None;
    while n < name.len() {
        let same = p < pattern.len() && (pattern[p] == '?' || pattern[p] == name[n]);
        if same {
            p += 1;
            n += 1;
        } else if p < pattern.len() && pattern[p] == '*' {
            star = Some((p, n));
            p += 1;
        } else if let Some((star_p, star_n)) = star {
            // Não casou: o `*` engole mais uma letra e tenta de novo.
            p = star_p + 1;
            n = star_n + 1;
            star = Some((star_p, star_n + 1));
        } else {
            return false;
        }
    }
    // Sobrou padrão: só vale se forem `*`.
    pattern[p..].iter().all(|c| *c == '*')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curingas() {
        assert!(matches("*.txt", "notes.txt", false));
        assert!(!matches("*.txt", "notes.txt.bak", false));
        assert!(matches("*.TXT", "notes.txt", false));
        assert!(!matches("*.TXT", "notes.txt", true));
        assert!(matches("photo?.jpg", "photo1.jpg", false));
        assert!(!matches("photo?.jpg", "photo12.jpg", false));
        assert!(matches("*", "", false));
        assert!(matches("a*b*c", "aXXbYYc", false));
        assert!(!matches("a*b*c", "aXXbYY", false));
        assert!(matches("report", "Report", false));
        assert!(matches("*2026*", "trip-2026-may.png", false));
    }

    #[test]
    fn varios_padroes() {
        assert!(matches_any("*.jpg; *.png", "a.png", false));
        assert!(!matches_any("*.jpg;*.png", "a.gif", false));
        assert!(!matches_any("", "a.gif", false));
    }
}
