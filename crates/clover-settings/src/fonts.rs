//! As fontes instaladas (para escolher a fonte da interface), pela ferramenta do
//! fontconfig: `fc-list : family` (decisão D17: ferramentas de linha de comando).
//! Cada linha traz os nomes de uma família separados por vírgula
//! (`DejaVu Sans,DejaVu Sans Condensed`); vale o primeiro.

/// As famílias genéricas (o fontconfig escolhe a fonte de verdade), sempre no topo.
const GENERIC: [&str; 3] = ["sans-serif", "serif", "monospace"];

/// As famílias da saída do `fc-list : family`: sem repetir, em ordem alfabética,
/// depois das genéricas.
pub fn parse_families(output: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for line in output.lines() {
        let name = line.split(',').next().unwrap_or("").trim();
        if name.is_empty() || found.iter().any(|f| f == name) {
            continue;
        }
        found.push(name.to_string());
    }
    found.sort_by_key(|name| name.to_lowercase());
    let mut families: Vec<String> = GENERIC.iter().map(|g| g.to_string()).collect();
    families.extend(found);
    families
}

/// As famílias instaladas (só as genéricas, se o `fc-list` não existir).
pub fn installed_families() -> Vec<String> {
    let output = std::process::Command::new("fc-list")
        .args([":", "family"])
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    parse_families(&output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn familias() {
        let output = "DejaVu Sans,DejaVu Sans Condensed\nNoto Serif\nDejaVu Sans\n\nabc Font\n";
        assert_eq!(
            parse_families(output),
            [
                "sans-serif",
                "serif",
                "monospace",
                "abc Font",
                "DejaVu Sans",
                "Noto Serif"
            ]
        );
        assert_eq!(parse_families("").len(), 3);
    }
}
