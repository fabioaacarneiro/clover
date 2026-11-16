//! Trabalho em segundo plano: ler a lista de redes Wi-Fi ou conectar leva alguns
//! segundos, e a janela não pode travar. O trabalho roda em outra linha de execução
//! (como uma goroutine) e o resultado volta por um canal; o `tick` do app o recebe.

use std::sync::mpsc::{Receiver, channel};

pub struct Background<T> {
    receiver: Option<Receiver<T>>,
    /// O último resultado que chegou.
    pub value: Option<T>,
}

impl<T: Send + 'static> Background<T> {
    pub fn new() -> Self {
        Background {
            receiver: None,
            value: None,
        }
    }

    /// Começa um trabalho (o resultado chega em `value`, depois de um `poll`).
    pub fn load(&mut self, work: impl FnOnce() -> T + Send + 'static) {
        let (sender, receiver) = channel();
        std::thread::spawn(move || {
            let _ = sender.send(work());
        });
        self.receiver = Some(receiver);
    }

    /// Ainda trabalhando?
    pub fn loading(&self) -> bool {
        self.receiver.is_some()
    }

    /// Pega o resultado, se já chegou. Devolve `true` quando chegou agora.
    pub fn poll(&mut self) -> bool {
        let Some(receiver) = &self.receiver else {
            return false;
        };
        match receiver.try_recv() {
            Ok(value) => {
                self.value = Some(value);
                self.receiver = None;
                true
            }
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delivers() {
        let mut job = Background::new();
        job.load(|| 6 * 7);
        for _ in 0..200 {
            if job.poll() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        assert_eq!(job.value, Some(42));
        assert!(!job.loading());
    }
}
