//! O gerenciador de pacotes da distro (apt, dnf, pacman, zypper): qual existe, como
//! buscar, e os comandos de instalar/remover/atualizar. Ler a saída dos programas é
//! feito em funções puras, testadas com saídas de exemplo.

use std::process::Command;

/// Um pacote encontrado.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub summary: String,
    pub installed: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Manager {
    Apt,
    Dnf,
    Pacman,
    Zypper,
    /// Para os testes: pacotes inventados, nada é instalado de verdade.
    Fake,
}

/// Roda um programa e devolve a saída (vazia se não der).
fn run(program: &str, args: &[&str]) -> String {
    let out = Command::new(program).args(args).output();
    out.map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default()
}

/// Procura um programa nas pastas do `PATH`.
pub fn installed(program: &str) -> bool {
    let path = std::env::var_os("PATH").unwrap_or_default();
    std::env::split_paths(&path).any(|dir| dir.join(program).is_file())
}

/// O gerenciador desta distro (`CLOVER_PKG_BACKEND=fake` força o de teste).
pub fn detect() -> Option<Manager> {
    if std::env::var("CLOVER_PKG_BACKEND").as_deref() == Ok("fake") {
        return Some(Manager::Fake);
    }
    [
        ("apt-get", Manager::Apt),
        ("dnf", Manager::Dnf),
        ("pacman", Manager::Pacman),
        ("zypper", Manager::Zypper),
    ]
    .into_iter()
    .find(|(program, _)| installed(program))
    .map(|(_, m)| m)
}

impl Manager {
    pub fn name(self) -> &'static str {
        match self {
            Manager::Apt => "APT",
            Manager::Dnf => "DNF",
            Manager::Pacman => "pacman",
            Manager::Zypper => "zypper",
            Manager::Fake => "test",
        }
    }

    /// Os nomes dos pacotes instalados (lento: chamar fora da linha da tela).
    pub fn installed_names(self) -> Vec<String> {
        match self {
            Manager::Apt => parse_installed_dpkg(&run(
                "dpkg-query",
                &["-W", "-f=${db:Status-Abbrev} ${Package}\\n"],
            )),
            Manager::Dnf | Manager::Zypper => parse_rpm_names(&run("rpm", &["-qa", "--qf", "%{NAME}\\n"])),
            Manager::Pacman => parse_lines(&run("pacman", &["-Qq"])),
            Manager::Fake => vec!["gimp-data".into(), "vlc".into()],
        }
    }

    /// Busca (lenta: chamar fora da linha da tela).
    pub fn search(self, query: &str) -> Vec<Package> {
        match self {
            Manager::Apt => {
                let found = parse_apt_search(&run("apt-cache", &["search", "--names-only", query]));
                mark_installed(found, &self.installed_names())
            }
            Manager::Dnf => {
                let found = parse_dnf_search(&run("dnf", &["search", "-q", query]));
                mark_installed(found, &self.installed_names())
            }
            Manager::Pacman => parse_pacman_search(&run("pacman", &["-Ss", query])),
            Manager::Zypper => parse_zypper_search(&run("zypper", &["--quiet", "search", query])),
            Manager::Fake => fake_packages()
                .into_iter()
                .filter(|p| p.name.contains(query))
                .collect(),
        }
    }

    /// O comando para rodar como root sem perguntas, pelo `pkexec` (que pede a senha na
    /// janela do agente do polkit): `apt-get install -y gimp`.
    pub fn root_command(self, action: Action, name: &str) -> Vec<String> {
        const APT: [&str; 2] = ["env", "DEBIAN_FRONTEND=noninteractive"];
        let words: Vec<&str> = match (self, action) {
            (Manager::Apt, Action::Install) => [&APT[..], &["apt-get", "install", "-y", name]].concat(),
            (Manager::Apt, Action::Remove) => [&APT[..], &["apt-get", "remove", "-y", name]].concat(),
            (Manager::Apt, Action::Upgrade) => vec![
                "sh",
                "-c",
                "apt-get update && DEBIAN_FRONTEND=noninteractive apt-get upgrade -y",
            ],
            (Manager::Dnf, Action::Install) => vec!["dnf", "install", "-y", name],
            (Manager::Dnf, Action::Remove) => vec!["dnf", "remove", "-y", name],
            (Manager::Dnf, Action::Upgrade) => vec!["dnf", "upgrade", "-y"],
            (Manager::Pacman, Action::Install) => vec!["pacman", "-S", "--noconfirm", name],
            (Manager::Pacman, Action::Remove) => vec!["pacman", "-R", "--noconfirm", name],
            (Manager::Pacman, Action::Upgrade) => vec!["pacman", "-Syu", "--noconfirm"],
            (Manager::Zypper, Action::Install) => vec!["zypper", "--non-interactive", "install", name],
            (Manager::Zypper, Action::Remove) => vec!["zypper", "--non-interactive", "remove", name],
            (Manager::Zypper, Action::Upgrade) => vec!["zypper", "--non-interactive", "update"],
            (Manager::Fake, _) => vec!["true"],
        };
        words.into_iter().map(str::to_string).collect()
    }

    /// O comando (com `sudo`) para rodar num terminal: o usuário vê e digita a senha.
    pub fn command(self, action: Action, name: &str) -> String {
        let (install, remove, upgrade) = match self {
            Manager::Apt => (
                "sudo apt install",
                "sudo apt remove",
                "sudo apt update && sudo apt upgrade".to_string(),
            ),
            Manager::Dnf => (
                "sudo dnf install",
                "sudo dnf remove",
                "sudo dnf upgrade".to_string(),
            ),
            Manager::Pacman => ("sudo pacman -S", "sudo pacman -R", "sudo pacman -Syu".to_string()),
            Manager::Zypper => (
                "sudo zypper install",
                "sudo zypper remove",
                "sudo zypper update".to_string(),
            ),
            Manager::Fake => ("echo install", "echo remove", "echo upgrade".to_string()),
        };
        match action {
            Action::Install => format!("{install} {name}"),
            Action::Remove => format!("{remove} {name}"),
            Action::Upgrade => upgrade,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Install,
    Remove,
    Upgrade,
}

fn fake_packages() -> Vec<Package> {
    let p = |name: &str, summary: &str, installed| Package {
        name: name.into(),
        summary: summary.into(),
        installed,
    };
    vec![
        p("gimp", "GNU Image Manipulation Program", false),
        p("gimp-data", "Data files for GIMP", true),
        p("vlc", "Multimedia player and streamer", false),
    ]
}

fn mark_installed(mut found: Vec<Package>, installed: &[String]) -> Vec<Package> {
    for p in &mut found {
        p.installed = installed.contains(&p.name);
    }
    found
}

/// `dpkg-query -W -f='${db:Status-Abbrev} ${Package}'`: só os `ii` (instalados de
/// verdade; `rc` é removido com a configuração ainda no disco).
fn parse_installed_dpkg(text: &str) -> Vec<String> {
    let installed = text.lines().filter_map(|line| line.strip_prefix("ii "));
    installed.map(|name| name.trim().to_string()).collect()
}

fn parse_lines(text: &str) -> Vec<String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(String::from)
        .collect()
}

/// `apt-cache search`: `nome - resumo`.
pub fn parse_apt_search(text: &str) -> Vec<Package> {
    text.lines()
        .filter_map(|line| {
            let (name, summary) = line.split_once(" - ")?;
            Some(Package {
                name: name.trim().into(),
                summary: summary.trim().into(),
                installed: false,
            })
        })
        .collect()
}

/// `dnf search`: `nome.arquitetura : resumo` (linhas de título "=== ..." são puladas).
pub fn parse_dnf_search(text: &str) -> Vec<Package> {
    text.lines()
        .filter(|l| !l.starts_with('='))
        .filter_map(|line| {
            let (left, summary) = line.split_once(" : ")?;
            let name = left
                .trim()
                .rsplit_once('.')
                .map(|(n, _)| n)
                .unwrap_or(left.trim());
            Some(Package {
                name: name.into(),
                summary: summary.trim().into(),
                installed: false,
            })
        })
        .collect()
}

/// `rpm -qa --qf '%{NAME}\n'`.
fn parse_rpm_names(text: &str) -> Vec<String> {
    parse_lines(text)
}

/// `pacman -Ss`: `repo/nome versão [installed]` e o resumo na linha seguinte.
pub fn parse_pacman_search(text: &str) -> Vec<Package> {
    let mut out: Vec<Package> = Vec::new();
    for line in text.lines() {
        if line.starts_with(char::is_whitespace) {
            if let Some(last) = out.last_mut() {
                last.summary = line.trim().into();
            }
            continue;
        }
        let Some(first) = line.split_whitespace().next() else {
            continue;
        };
        let name = first.rsplit_once('/').map(|(_, n)| n).unwrap_or(first);
        out.push(Package {
            name: name.into(),
            summary: String::new(),
            installed: line.contains("[installed"),
        });
    }
    out
}

/// `zypper search`: tabela `S | Nome | Resumo | Tipo` (`i` = instalado).
pub fn parse_zypper_search(text: &str) -> Vec<Package> {
    text.lines()
        .filter_map(|line| {
            let cols: Vec<&str> = line.split('|').map(str::trim).collect();
            if cols.len() < 3 || cols[1] == "Name" || cols[1].starts_with('-') {
                return None;
            }
            Some(Package {
                name: cols[1].into(),
                summary: cols[2].into(),
                installed: cols[0].starts_with('i'),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dpkg_instalados() {
        let out = "ii  gimp\nrc  old-app\nii  vlc\n";
        assert_eq!(parse_installed_dpkg(out), ["gimp", "vlc"]);
    }

    #[test]
    fn apt() {
        let out = "gimp - GNU Image Manipulation Program\ngimp-data - Data files for GIMP\n";
        let found = mark_installed(parse_apt_search(out), &["gimp-data".to_string()]);
        assert_eq!(found.len(), 2);
        assert_eq!(found[0].name, "gimp");
        assert!(!found[0].installed && found[1].installed);
    }

    #[test]
    fn dnf() {
        let out =
            "======== Name Exactly Matched: gimp ========\ngimp.x86_64 : GNU Image Manipulation Program\n";
        assert_eq!(
            parse_dnf_search(out),
            vec![Package {
                name: "gimp".into(),
                summary: "GNU Image Manipulation Program".into(),
                installed: false
            }]
        );
    }

    #[test]
    fn pacman() {
        let out = "extra/gimp 2.10.36-1 [installed]\n    GNU Image Manipulation Program\nextra/vlc 3.0-1\n    Media player\n";
        let found = parse_pacman_search(out);
        assert_eq!(found.len(), 2);
        assert!(found[0].installed);
        assert_eq!(found[1].summary, "Media player");
    }

    #[test]
    fn zypper() {
        let out = "S | Name | Summary | Type\n--+------+---------+-----\ni | gimp | Image editor | package\n  | vlc  | Player | package\n";
        let found = parse_zypper_search(out);
        assert_eq!(found.len(), 2);
        assert!(found[0].installed && !found[1].installed);
    }

    #[test]
    fn commands() {
        assert_eq!(
            Manager::Apt.command(Action::Install, "gimp"),
            "sudo apt install gimp"
        );
        assert_eq!(
            Manager::Pacman.command(Action::Remove, "vlc"),
            "sudo pacman -R vlc"
        );
        assert!(Manager::Dnf.command(Action::Upgrade, "").contains("upgrade"));
        assert_eq!(
            Manager::Apt.root_command(Action::Install, "gimp"),
            [
                "env",
                "DEBIAN_FRONTEND=noninteractive",
                "apt-get",
                "install",
                "-y",
                "gimp"
            ]
        );
        assert_eq!(
            Manager::Pacman.root_command(Action::Upgrade, ""),
            ["pacman", "-Syu", "--noconfirm"]
        );
    }
}
