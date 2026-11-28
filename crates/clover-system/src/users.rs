//! As contas de pessoas do computador (`/etc/passwd`), para as Configurações e a
//! tela de login.

/// Uma conta de pessoa (não as contas internas do sistema).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub name: String,
    pub full_name: String,
}

/// `/etc/passwd` → as contas de pessoas (número 1000 a 59999, com shell de verdade).
pub fn parse_users(passwd: &str) -> Vec<User> {
    passwd
        .lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split(':').collect();
            if f.len() < 7 {
                return None;
            }
            let uid: u32 = f[2].parse().ok()?;
            let real_shell = !f[6].ends_with("nologin") && !f[6].ends_with("false");
            if !(1000..60000).contains(&uid) || !real_shell {
                return None;
            }
            let full_name = f[4].split(',').next().unwrap_or("").to_string();
            Some(User {
                name: f[0].to_string(),
                full_name,
            })
        })
        .collect()
}

/// Nome de conta aceitável (letras minúsculas, números, `-` e `_`, começando por letra).
pub fn valid_user_name(name: &str) -> bool {
    let mut chars = name.chars();
    let first_ok = chars.next().is_some_and(|c| c.is_ascii_lowercase());
    first_ok
        && name.len() <= 32
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// As contas deste computador.
pub fn people() -> Vec<User> {
    parse_users(&std::fs::read_to_string("/etc/passwd").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn users_and_names() {
        let passwd = "root:x:0:0:root:/root:/bin/bash\nfabio:x:1000:1000:Fabio Carneiro,,,:/home/fabio:/bin/bash\n\
                      nobody:x:65534:65534:nobody:/nonexistent:/usr/sbin/nologin\nsvc:x:1001:1001::/x:/bin/false\n";
        let users = parse_users(passwd);
        assert_eq!(
            users,
            vec![User {
                name: "fabio".into(),
                full_name: "Fabio Carneiro".into()
            }]
        );
        assert!(valid_user_name("maria_2"));
        assert!(!valid_user_name("Maria"));
        assert!(!valid_user_name("2maria"));
        assert!(!valid_user_name("ma ria"));
        assert!(!valid_user_name(""));
    }
}
