//! A conversa com o `polkit-agent-helper-1`, o programa do polkit (com permissão de
//! root) que confere a senha pelo PAM e avisa o serviço do polkit do resultado.
//!
//! O protocolo é de linhas: chamamos `polkit-agent-helper-1 USUÁRIO` e mandamos o
//! bilhete (cookie) na primeira linha da entrada. Ele responde:
//! - `PAM_PROMPT_ECHO_OFF Password: ` → quer a senha (mandamos numa linha);
//! - `PAM_PROMPT_ECHO_ON ...` → quer um texto visível (não usado no login comum);
//! - `PAM_ERROR_MSG ...` / `PAM_TEXT_INFO ...` → avisos para mostrar;
//! - `SUCCESS` ou `FAILURE` → terminou.

use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Command, Stdio};

/// Onde as distros põem o programa.
const HELPER_PATHS: [&str; 4] = [
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-1/polkit-agent-helper-1",
];

/// Uma linha da saída do programa.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelperLine {
    /// Quer uma resposta (`echo`: a resposta aparece na tela, não é senha).
    Prompt {
        echo: bool,
        text: String,
    },
    Error(String),
    Info(String),
    Success,
    Failure,
    Other(String),
}

pub fn parse_line(line: &str) -> HelperLine {
    let line = line.trim_end_matches(['\n', '\r']);
    if line == "SUCCESS" {
        return HelperLine::Success;
    }
    if line == "FAILURE" {
        return HelperLine::Failure;
    }
    if let Some(text) = line.strip_prefix("PAM_PROMPT_ECHO_OFF") {
        return HelperLine::Prompt {
            echo: false,
            text: text.trim().to_string(),
        };
    }
    if let Some(text) = line.strip_prefix("PAM_PROMPT_ECHO_ON") {
        return HelperLine::Prompt {
            echo: true,
            text: text.trim().to_string(),
        };
    }
    if let Some(text) = line.strip_prefix("PAM_ERROR_MSG") {
        return HelperLine::Error(text.trim().to_string());
    }
    if let Some(text) = line.strip_prefix("PAM_TEXT_INFO") {
        return HelperLine::Info(text.trim().to_string());
    }
    HelperLine::Other(line.to_string())
}

/// O comando do programa: `CLOVER_POLKIT_HELPER` (testes; pode ter argumentos, como
/// `sh falso.sh`) ou o primeiro que existir nas pastas das distros.
pub fn helper_command() -> Option<Vec<String>> {
    if let Ok(custom) = std::env::var("CLOVER_POLKIT_HELPER") {
        let parts: Vec<String> = custom.split_whitespace().map(str::to_string).collect();
        return (!parts.is_empty()).then_some(parts);
    }
    let found = HELPER_PATHS.iter().find(|p| Path::new(p).exists())?;
    Some(vec![found.to_string()])
}

/// Confere a senha de `user`. `Ok` = o polkit já sabe que deu certo; `Err` traz o
/// texto para mostrar.
pub fn authenticate(command: &[String], user: &str, cookie: &str, password: &str) -> Result<(), String> {
    let (program, args) = command.split_first().ok_or("no authentication helper")?;
    let mut child = Command::new(program)
        .args(args)
        .arg(user)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Cannot start {program}: {e}"))?;
    let mut input = child.stdin.take().ok_or("no input")?;
    let output = child.stdout.take().ok_or("no output")?;
    let send = |input: &mut std::process::ChildStdin, text: &str| {
        writeln!(input, "{text}").and_then(|_| input.flush())
    };
    send(&mut input, cookie).map_err(|e| e.to_string())?;
    let mut answered = false;
    let mut last_message = None;
    let mut result = Err("The authentication helper stopped".to_string());
    for line in BufReader::new(output).lines() {
        let Ok(line) = line else { break };
        match parse_line(&line) {
            HelperLine::Prompt { .. } if !answered => {
                answered = true;
                send(&mut input, password).map_err(|e| e.to_string())?;
            }
            HelperLine::Prompt { text, .. } => {
                // Um segundo pedido (código de verificação, senha nova...): ainda não.
                result = Err(format!("Not supported yet: {text}"));
                let _ = child.kill();
                break;
            }
            HelperLine::Error(text) | HelperLine::Info(text) => last_message = Some(text),
            HelperLine::Success => {
                result = Ok(());
                break;
            }
            HelperLine::Failure => {
                result = Err(last_message
                    .clone()
                    .unwrap_or_else(|| "The password is incorrect. Try again.".to_string()));
                break;
            }
            HelperLine::Other(_) => {}
        }
    }
    let _ = child.wait();
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linhas() {
        assert_eq!(
            parse_line("PAM_PROMPT_ECHO_OFF Password: \n"),
            HelperLine::Prompt {
                echo: false,
                text: "Password:".into()
            }
        );
        assert_eq!(parse_line("SUCCESS"), HelperLine::Success);
        assert_eq!(parse_line("FAILURE\n"), HelperLine::Failure);
        assert_eq!(
            parse_line("PAM_ERROR_MSG Account locked"),
            HelperLine::Error("Account locked".into())
        );
        assert_eq!(parse_line("x"), HelperLine::Other("x".into()));
    }

    /// Um programa falso no lugar do de verdade: senha "secret" dá certo.
    #[test]
    fn conversa_com_o_programa() {
        let script = std::env::temp_dir().join(format!("clover-polkit-helper-{}.sh", std::process::id()));
        std::fs::write(
            &script,
            "read cookie; [ \"$cookie\" = c1 ] || exit 1; echo 'PAM_PROMPT_ECHO_OFF Password: '; read pw; \
             if [ \"$pw\" = secret ]; then echo SUCCESS; else echo 'PAM_ERROR_MSG Wrong'; echo FAILURE; fi",
        )
        .unwrap();
        let command = vec!["sh".to_string(), script.display().to_string()];
        assert_eq!(authenticate(&command, "ana", "c1", "secret"), Ok(()));
        assert_eq!(
            authenticate(&command, "ana", "c1", "nope"),
            Err("Wrong".to_string())
        );
        std::fs::remove_file(script).unwrap();
    }
}
