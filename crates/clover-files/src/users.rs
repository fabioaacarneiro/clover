//! Os nomes dos usuários e dos grupos pelo número (a coluna Owner e as
//! propriedades), lidos do `/etc/passwd` e do `/etc/group`.

use std::collections::HashMap;

/// Número → nome de todos os usuários do sistema (vazio se não der para ler).
pub fn read_user_names() -> HashMap<u32, String> {
    let text = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    parse_passwd(&text)
}

/// Número → nome de todos os grupos do sistema.
pub fn read_group_names() -> HashMap<u32, String> {
    let text = std::fs::read_to_string("/etc/group").unwrap_or_default();
    // O `/etc/group` tem o mesmo começo de linha: `nome:x:número:...`.
    parse_passwd(&text)
}

/// Lê as linhas `nome:x:número:...` do `/etc/passwd` (e do `/etc/group`).
pub fn parse_passwd(text: &str) -> HashMap<u32, String> {
    let mut names = HashMap::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() < 3 {
            continue;
        }
        if let Ok(uid) = fields[2].parse::<u32>() {
            names.insert(uid, fields[0].to_string());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_o_passwd() {
        let names = parse_passwd(
            "root:x:0:0:root:/root:/bin/bash\n# comentário\nana:x:1000:1000:Ana:/home/ana:/bin/sh\nruim\n",
        );
        assert_eq!(names.get(&0).map(String::as_str), Some("root"));
        assert_eq!(names.get(&1000).map(String::as_str), Some("ana"));
        assert_eq!(names.len(), 2);
    }
}
