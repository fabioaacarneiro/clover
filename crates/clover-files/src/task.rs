//! Um trabalho das ferramentas (dividir, juntar, destruir) rodando numa thread, para
//! a janela não travar com um arquivo grande. No fim, a mensagem (de sucesso ou de
//! erro) vai para a barra de status e a pasta é lida de novo.

use std::sync::mpsc;

use clover_ui::Waker;

pub struct Task {
    /// O que está sendo feito ("Splitting video.mp4…"), para a barra de status.
    pub label: String,
    result: mpsc::Receiver<String>,
}

impl Task {
    /// Roda `work` numa thread. `work` devolve a mensagem para mostrar no fim.
    pub fn start(
        label: String,
        waker: Option<Waker>,
        work: impl FnOnce() -> String + Send + 'static,
    ) -> Task {
        let (sender, result) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sender.send(work());
            if let Some(waker) = waker {
                waker.wake();
            }
        });
        Task { label, result }
    }

    /// A mensagem do fim, se já acabou.
    pub fn finished(&self) -> Option<String> {
        self.result.try_recv().ok()
    }
}
