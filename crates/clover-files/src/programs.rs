//! Os botões de programas (a "Application Toolbar" do Explorer++): cada botão tem um
//! nome e um comando. Clicar roda o comando na pasta mostrada; os itens escolhidos
//! vão no fim, como argumentos (`gimp` com duas fotos escolhidas abre as duas).
//!
//! Ficam em `~/.local/share/clover/files-programs` (`nome<TAB>comando` por linha),
//! como os favoritos (`bookmarks.rs`).

use std::path::{Path, PathBuf};

use crate::bookmarks::{clean, data_file};

#[derive(Clone, Debug, PartialEq)]
pub struct Program {
    pub name: String,
    pub command: String,
}

/// O arquivo dos botões de programas.
pub fn programs_file() -> PathBuf {
    data_file("files-programs")
}

pub fn load(path: &Path) -> Vec<Program> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    parse(&text)
}

pub fn save(path: &Path, programs: &[Program]) -> std::io::Result<()> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    std::fs::write(path, to_text(programs))
}

pub fn to_text(programs: &[Program]) -> String {
    let mut text = String::new();
    for program in programs {
        text.push_str(&clean(&program.name));
        text.push('\t');
        text.push_str(&clean(&program.command));
        text.push('\n');
    }
    text
}

/// Lê o texto; linhas sem comando são puladas.
pub fn parse(text: &str) -> Vec<Program> {
    let mut programs = Vec::new();
    for line in text.lines() {
        let Some((name, command)) = line.split_once('\t') else {
            continue;
        };
        if command.trim().is_empty() {
            continue;
        }
        programs.push(Program {
            name: name.to_string(),
            command: command.to_string(),
        });
    }
    programs
}

/// Separa o comando em palavras, como o shell faz com espaços e aspas:
/// `code --new-window "/tmp/meu projeto"` → `code`, `--new-window`,
/// `/tmp/meu projeto`. (Sem variáveis nem `|`: o comando não passa por um shell.)
pub fn split_command(command: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    // A aspa aberta agora (`'` ou `"`), se houver.
    let mut quote: Option<char> = None;
    for c in command.chars() {
        match quote {
            Some(open) if c == open => quote = None,
            Some(_) => word.push(c),
            None if c == '"' || c == '\'' => {
                quote = Some(c);
                in_word = true;
            }
            None if c.is_whitespace() => {
                if in_word {
                    words.push(std::mem::take(&mut word));
                    in_word = false;
                }
            }
            None => {
                word.push(c);
                in_word = true;
            }
        }
    }
    if in_word {
        words.push(word);
    }
    words
}

/// O programa e os argumentos: as palavras do comando e, no fim, os itens
/// escolhidos. `None` se o comando está vazio.
pub fn command_line(command: &str, selected: &[PathBuf]) -> Option<(String, Vec<String>)> {
    let mut words = split_command(command);
    if words.is_empty() {
        return None;
    }
    let program = words.remove(0);
    for path in selected {
        words.push(path.to_string_lossy().into_owned());
    }
    Some((program, words))
}

/// O nome do ícone do programa: o do executável sem a pasta (`/usr/bin/gimp` →
/// `gimp`), que costuma ser o nome do ícone no tema.
pub fn icon_name(command: &str) -> String {
    let first = split_command(command).into_iter().next().unwrap_or_default();
    match Path::new(&first).file_name() {
        Some(name) => name.to_string_lossy().into_owned(),
        None => first,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palavras_com_aspas() {
        assert_eq!(split_command("gimp"), vec!["gimp"]);
        assert_eq!(
            split_command("code  --new-window \"/tmp/meu projeto\""),
            vec!["code", "--new-window", "/tmp/meu projeto"]
        );
        assert_eq!(split_command("echo 'a \"b\"' c"), vec!["echo", "a \"b\"", "c"]);
        // Aspas vazias são uma palavra vazia; espaços sozinhos, nada.
        assert_eq!(split_command("x \"\""), vec!["x", ""]);
        assert!(split_command("   ").is_empty());
    }

    #[test]
    fn itens_escolhidos_vao_no_fim() {
        let selected = vec![
            PathBuf::from("/home/ana/a b.png"),
            PathBuf::from("/home/ana/c.png"),
        ];
        let (program, args) = command_line("gimp -n", &selected).unwrap();
        assert_eq!(program, "gimp");
        assert_eq!(args, vec!["-n", "/home/ana/a b.png", "/home/ana/c.png"]);
        assert_eq!(command_line("  ", &selected), None);
    }

    #[test]
    fn nome_do_icone() {
        assert_eq!(icon_name("/usr/bin/gimp %f"), "gimp");
        assert_eq!(icon_name("firefox --new-tab"), "firefox");
        assert_eq!(icon_name(""), "");
    }

    #[test]
    fn vai_e_volta_e_grava() {
        let list = vec![
            Program {
                name: "Editor".into(),
                command: "clover-terminal -e nvim".into(),
            },
            Program {
                name: "Fotos".into(),
                command: "gimp".into(),
            },
        ];
        assert_eq!(parse(&to_text(&list)), list);
        assert!(parse("Sem comando\t  \nlixo\n").is_empty());
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clover/files-programs");
        save(&path, &list).unwrap();
        assert_eq!(load(&path), list);
    }
}
