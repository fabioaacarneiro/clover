//! Quem pode confirmar um pedido do polkit. O polkit manda "identidades": um usuário
//! (`unix-user`, pelo número) ou um grupo (`unix-group`: no Debian, quem está no grupo
//! `sudo`; no Fedora e no Arch, `wheel`). Aqui viram nomes de usuário, lendo o
//! `/etc/passwd` e o `/etc/group`.

/// Uma identidade do polkit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Identity {
    User(u32),
    Group(u32),
}

/// Uma linha do `/etc/passwd`: `nome:x:uid:gid:...`.
fn passwd_entry(line: &str) -> Option<(&str, u32, u32)> {
    let mut fields = line.split(':');
    let name = fields.next()?;
    let _password = fields.next()?;
    let uid = fields.next()?.parse().ok()?;
    let gid = fields.next()?.parse().ok()?;
    Some((name, uid, gid))
}

/// Uma linha do `/etc/group`: `nome:x:gid:membro1,membro2`.
fn group_entry(line: &str) -> Option<(u32, Vec<&str>)> {
    let mut fields = line.split(':');
    let _name = fields.next()?;
    let _password = fields.next()?;
    let gid = fields.next()?.parse().ok()?;
    let members = fields.next().unwrap_or("");
    let members = members.split(',').filter(|m| !m.is_empty()).collect();
    Some((gid, members))
}

/// Os nomes de usuário das identidades, sem repetir, na ordem; `current` (quem está
/// usando o computador) vai para o começo se estiver na lista.
pub fn usernames(identities: &[Identity], passwd: &str, group: &str, current: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    let mut add = |name: &str| {
        if !names.iter().any(|n| n == name) {
            names.push(name.to_string());
        }
    };
    for identity in identities {
        match *identity {
            Identity::User(uid) => {
                for (name, entry_uid, _) in passwd.lines().filter_map(passwd_entry) {
                    if entry_uid == uid {
                        add(name);
                    }
                }
            }
            Identity::Group(gid) => {
                // Os membros listados no grupo e quem tem o grupo como principal.
                for (group_gid, members) in group.lines().filter_map(group_entry) {
                    if group_gid == gid {
                        members.iter().for_each(|m| add(m));
                    }
                }
                for (name, _, entry_gid) in passwd.lines().filter_map(passwd_entry) {
                    if entry_gid == gid {
                        add(name);
                    }
                }
            }
        }
    }
    if let Some(index) = names.iter().position(|n| n == current) {
        let me = names.remove(index);
        names.insert(0, me);
    }
    names
}

/// Os nomes de usuário lendo os arquivos do sistema.
pub fn usernames_from_system(identities: &[Identity]) -> Vec<String> {
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    let group = std::fs::read_to_string("/etc/group").unwrap_or_default();
    let current = std::env::var("USER").unwrap_or_default();
    usernames(identities, &passwd, &group, &current)
}

#[cfg(test)]
mod tests {
    use super::*;

    const PASSWD: &str = "root:x:0:0:root:/root:/bin/bash\nana:x:1000:1000::/home/ana:/bin/bash\nbia:x:1001:27::/home/bia:/bin/sh\n";
    const GROUP: &str = "root:x:0:\nsudo:x:27:ana,carlos\nana:x:1000:\n";

    #[test]
    fn grupo_sudo_e_usuario() {
        let names = usernames(&[Identity::Group(27)], PASSWD, GROUP, "nobody");
        // Membros do grupo, depois quem tem o grupo como principal.
        assert_eq!(names, ["ana", "carlos", "bia"]);
        let names = usernames(&[Identity::User(0), Identity::Group(27)], PASSWD, GROUP, "bia");
        // Quem está usando vai para o começo.
        assert_eq!(names, ["bia", "root", "ana", "carlos"]);
        assert!(usernames(&[Identity::User(42)], PASSWD, GROUP, "ana").is_empty());
    }
}
