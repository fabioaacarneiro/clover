//! Instalar, remover e atualizar sem terminal: o comando roda como root pelo `pkexec`
//! (a senha é pedida na janela do agente do polkit do clover, decisão D22), numa thread;
//! a saída chega linha a linha para a tela mostrar o andamento.

use std::io::{BufRead, BufReader};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};

/// O que a thread manda.
enum Update {
    Line(String),
    Done(Result<(), String>),
}

/// Um comando rodando.
pub struct Job {
    /// "Installing gimp".
    pub label: String,
    /// A última linha da saída (o andamento).
    pub last_line: String,
    receiver: Receiver<Update>,
}

/// O resultado pelo código de saída. O `pkexec` usa 126 quando a pessoa desiste da
/// senha e 127 quando não conseguiu pedir a permissão (sem agente do polkit, por
/// exemplo).
pub fn exit_result(code: Option<i32>) -> Result<(), String> {
    match code {
        Some(0) => Ok(()),
        Some(126) => Err("Cancelled: the password was not confirmed.".into()),
        Some(127) => Err("Could not get permission (is the polkit agent running?).".into()),
        Some(code) => Err(format!("Failed (exit code {code}).")),
        None => Err("Stopped.".into()),
    }
}

impl Job {
    /// Começa `command` (programa e argumentos) numa thread.
    pub fn start(label: String, command: Vec<String>) -> Job {
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let result = run(&command, |line| {
                let _ = sender.send(Update::Line(line));
            });
            let _ = sender.send(Update::Done(result));
        });
        Job {
            label,
            last_line: String::new(),
            receiver,
        }
    }

    /// Recolhe o que chegou. `Some(resultado)` quando o comando terminou.
    pub fn poll(&mut self) -> (bool, Option<Result<(), String>>) {
        let mut changed = false;
        while let Ok(update) = self.receiver.try_recv() {
            changed = true;
            match update {
                Update::Line(line) => self.last_line = line,
                Update::Done(result) => return (true, Some(result)),
            }
        }
        (changed, None)
    }
}

/// Roda e passa cada linha da saída (a de erro junto) para `on_line`.
fn run(command: &[String], mut on_line: impl FnMut(String)) -> Result<(), String> {
    let (program, args) = command.split_first().ok_or("empty command")?;
    let mut child = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("Cannot run {program}: {e}"))?;
    // A saída de erro numa thread à parte (as duas encheriam o cano se lidas em fila).
    let errors = child.stderr.take().map(|stderr| {
        std::thread::spawn(move || {
            let lines: Vec<String> = BufReader::new(stderr).lines().map_while(Result::ok).collect();
            lines
        })
    });
    if let Some(stdout) = child.stdout.take() {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if !line.trim().is_empty() {
                on_line(line);
            }
        }
    }
    let error_lines = errors.and_then(|t| t.join().ok()).unwrap_or_default();
    let status = child.wait().map_err(|e| e.to_string())?;
    let result = exit_result(status.code());
    // No erro, a última linha da saída de erro explica melhor.
    match (result, error_lines.last()) {
        (Err(_), Some(line)) if status.code() != Some(126) && status.code() != Some(127) => Err(line.clone()),
        (result, _) => result,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn codigos() {
        assert_eq!(exit_result(Some(0)), Ok(()));
        assert!(exit_result(Some(126)).unwrap_err().contains("Cancelled"));
        assert!(exit_result(Some(127)).unwrap_err().contains("polkit"));
        assert!(exit_result(Some(100)).unwrap_err().contains("100"));
    }

    #[test]
    fn linhas_e_erro() {
        let mut lines = Vec::new();
        let command = ["sh", "-c", "echo one; echo two; echo bad >&2; exit 3"]
            .map(String::from)
            .to_vec();
        let result = run(&command, |l| lines.push(l));
        assert_eq!(lines, ["one", "two"]);
        assert_eq!(result, Err("bad".to_string()));
    }
}
