//! O programa do terminal (o shell) num pseudoterminal (PTY).
//!
//! Um PTY é um par de pontas: o programa usa a ponta "escrava" como se fosse um
//! terminal de verdade (stdin, stdout, stderr), e nós ficamos com a "mestre": o que
//! escrevemos nela o programa lê como teclado, e o que ele escreve nós lemos.
//!
//! A leitura fica numa thread: cada pedaço lido vai por um canal e acorda a janela.
//! A escrita também (colar um texto grande num programa que não lê não trava a tela).

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc;

use rustix::fs::{Mode, OFlags};
use rustix::pty::{OpenptFlags, grantpt, openpt, ptsname, unlockpt};
use rustix::termios::{Winsize, tcsetwinsize};

/// Tamanho do terminal em células e em pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    pub cols: u16,
    pub rows: u16,
    pub width: u16,
    pub height: u16,
}

/// O que chega da thread de leitura.
pub enum Output {
    /// Bytes que o programa escreveu.
    Bytes(Vec<u8>),
    /// O programa terminou (todos fecharam o terminal).
    Closed,
}

pub struct Pty {
    master: File,
    child: Child,
    writes: mpsc::Sender<Vec<u8>>,
}

impl Pty {
    /// Abre o PTY e inicia `program` com `args` (na pasta `directory`, se existir).
    /// A saída chega em `output`; `wake` é chamado depois de cada envio.
    pub fn spawn(
        program: &str,
        args: &[String],
        directory: Option<PathBuf>,
        size: Size,
        output: mpsc::Sender<Output>,
        wake: impl Fn() + Send + 'static,
    ) -> std::io::Result<Pty> {
        let master = openpt(OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC)?;
        grantpt(&master)?;
        unlockpt(&master)?;
        let slave_name = ptsname(&master, Vec::new())?;
        let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC;
        let slave: OwnedFd = rustix::fs::open(slave_name.as_c_str(), flags, Mode::empty())?;
        set_size(master.as_fd(), size)?;

        let mut command = Command::new(program);
        command
            .args(args)
            .env("TERM", "xterm-256color")
            .env("COLORTERM", "truecolor")
            .env("TERM_PROGRAM", "clover-terminal")
            .env_remove("COLUMNS")
            .env_remove("LINES")
            .stdin(Stdio::from(slave.try_clone()?))
            .stdout(Stdio::from(slave.try_clone()?))
            .stderr(Stdio::from(slave));
        let home = std::env::var_os("HOME").map(PathBuf::from);
        if let Some(dir) = directory.filter(|d| d.is_dir()).or(home) {
            command.current_dir(dir);
        }
        become_terminal_owner(&mut command);
        let child = command.spawn()?;

        let master = File::from(master);
        start_reader(master.try_clone()?, output, wake);
        let writes = start_writer(master.try_clone()?);
        Ok(Pty {
            master,
            child,
            writes,
        })
    }

    /// Manda bytes ao programa (o que o usuário digitou ou colou).
    pub fn write(&self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            let _ = self.writes.send(bytes);
        }
    }

    /// Avisa o programa do tamanho novo (ele recebe o sinal SIGWINCH e redesenha).
    pub fn resize(&self, size: Size) {
        let _ = set_size(self.master.as_fd(), size);
    }

    /// A pasta atual do programa (para abrir outra janela no mesmo lugar).
    pub fn current_dir(&self) -> Option<PathBuf> {
        std::fs::read_link(format!("/proc/{}/cwd", self.child.id())).ok()
    }

    /// Recolhe o processo se ele já terminou (para não ficar um "zumbi").
    pub fn reap(&mut self) {
        let _ = self.child.try_wait();
    }
}

/// No processo filho, antes de rodar o programa: vira líder de uma sessão nova e
/// adota o PTY como o seu terminal (assim Ctrl+C chega a ele como sinal).
fn become_terminal_owner(command: &mut Command) {
    use std::os::unix::process::CommandExt;
    // Seguro: o `pre_exec` roda no filho entre o fork e o exec, onde só se pode
    // chamar funções simples do sistema — e é só o que fazemos (setsid e um ioctl
    // na entrada padrão, que já é o PTY).
    unsafe {
        command.pre_exec(|| {
            rustix::process::setsid()?;
            rustix::process::ioctl_tiocsctty(BorrowedFd::borrow_raw(0))?;
            Ok(())
        });
    }
}

/// Lê a saída do programa numa thread até ele terminar.
fn start_reader(mut reader: File, output: mpsc::Sender<Output>, wake: impl Fn() + Send + 'static) {
    std::thread::spawn(move || {
        let mut buffer = vec![0u8; 64 * 1024];
        loop {
            match reader.read(&mut buffer) {
                Ok(n) if n > 0 => {
                    if output.send(Output::Bytes(buffer[..n].to_vec())).is_err() {
                        break;
                    }
                    wake();
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                // Fim: o Linux devolve um erro (EIO) quando ninguém mais usa o terminal.
                _ => {
                    let _ = output.send(Output::Closed);
                    wake();
                    break;
                }
            }
        }
    });
}

/// Escreve no PTY numa thread; devolve o canal para mandar os bytes.
fn start_writer(mut writer: File) -> mpsc::Sender<Vec<u8>> {
    let (sender, pending) = mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        for bytes in pending {
            if writer.write_all(&bytes).is_err() {
                break;
            }
        }
    });
    sender
}

fn set_size(fd: BorrowedFd, size: Size) -> std::io::Result<()> {
    let winsize = Winsize {
        ws_row: size.rows,
        ws_col: size.cols,
        ws_xpixel: size.width,
        ws_ypixel: size.height,
    };
    tcsetwinsize(fd, winsize)?;
    Ok(())
}

/// O shell do usuário: `$SHELL`, ou o da conta (`/etc/passwd`), ou `/bin/sh`.
pub fn user_shell() -> String {
    if let Ok(shell) = std::env::var("SHELL")
        && !shell.is_empty()
    {
        return shell;
    }
    let uid = rustix::process::getuid().as_raw().to_string();
    let passwd = std::fs::read_to_string("/etc/passwd").unwrap_or_default();
    for line in passwd.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.len() >= 7 && fields[2] == uid && !fields[6].is_empty() {
            return fields[6].to_string();
        }
    }
    "/bin/sh".into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roda_um_programa_e_le_a_saida() {
        let (sender, receiver) = mpsc::channel();
        let size = Size {
            cols: 33,
            rows: 7,
            width: 0,
            height: 0,
        };
        let args = vec!["-c".to_string(), "stty size; tty; echo fim".to_string()];
        let mut pty = Pty::spawn("sh", &args, None, size, sender, || {}).unwrap();
        let mut text = Vec::new();
        while let Ok(Output::Bytes(chunk)) = receiver.recv_timeout(std::time::Duration::from_secs(5)) {
            text.extend(chunk);
        }
        pty.reap();
        let text = String::from_utf8_lossy(&text);
        assert!(text.contains("7 33"), "{text}");
        assert!(text.contains("/dev/pts/"), "{text}");
        assert!(text.contains("fim"), "{text}");
    }
}
