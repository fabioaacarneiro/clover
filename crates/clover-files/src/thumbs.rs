//! Miniaturas das fotos (JPEG e PNG): o modo Thumbnails da lista e o painel de
//! detalhes (cada um num tamanho; guardadas por foto e tamanho).
//!
//! Decodificar uma foto de celular leva décimos de segundo: uma thread só faz isso, uma
//! foto por vez, e a janela pede de novo o desenho quando cada uma fica pronta. Fotos
//! enormes (mais de 40 MB) ficam com o ícone comum.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc;

use clover_draw::Pixmap;
use clover_ui::Waker;

const MAX_BYTES: u64 = 40 * 1024 * 1024;

/// O arquivo tem extensão de foto que sabemos abrir.
pub fn is_picture(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    matches!(ext.as_deref(), Some("png" | "jpg" | "jpeg"))
}

/// O estado de uma miniatura.
enum Thumb {
    /// Pedida, a thread ainda não terminou.
    Loading,
    Ready(Pixmap),
    /// Não deu para abrir: fica o ícone comum.
    Failed,
}

/// Uma foto num tamanho (pixels).
type Key = (PathBuf, u32);

pub struct Thumbnails {
    cache: HashMap<Key, Thumb>,
    requests: Option<mpsc::Sender<Key>>,
    results: mpsc::Receiver<(Key, Option<Pixmap>)>,
    results_sender: mpsc::Sender<(Key, Option<Pixmap>)>,
}

impl Default for Thumbnails {
    fn default() -> Self {
        Self::new()
    }
}

impl Thumbnails {
    pub fn new() -> Thumbnails {
        let (results_sender, results) = mpsc::channel();
        Thumbnails {
            cache: HashMap::new(),
            requests: None,
            results,
            results_sender,
        }
    }

    /// Liga a thread (precisa do `Waker` da janela, que chega depois de abrir).
    pub fn start(&mut self, waker: Waker) {
        let (requests, incoming) = mpsc::channel::<Key>();
        let results = self.results_sender.clone();
        std::thread::spawn(move || {
            for (path, size) in incoming {
                let small_enough = std::fs::metadata(&path).is_ok_and(|m| m.len() <= MAX_BYTES);
                let thumb = small_enough
                    .then(|| clover_draw::image::thumbnail(&path, size))
                    .flatten();
                if results.send(((path, size), thumb)).is_err() {
                    return;
                }
                waker.wake();
            }
        });
        self.requests = Some(requests);
    }

    /// Recolhe as que ficaram prontas. `true` se chegou alguma (desenhar de novo).
    pub fn collect(&mut self) -> bool {
        let mut any = false;
        while let Ok((key, thumb)) = self.results.try_recv() {
            let state = match thumb {
                Some(pixmap) => Thumb::Ready(pixmap),
                None => Thumb::Failed,
            };
            self.cache.insert(key, state);
            any = true;
        }
        any
    }

    /// A miniatura de `path` em `size` pixels, se já estiver pronta; senão pede.
    pub fn get(&mut self, path: &Path, size: u32) -> Option<&Pixmap> {
        let key = (path.to_path_buf(), size);
        if !self.cache.contains_key(&key) {
            let requests = self.requests.as_ref()?;
            let _ = requests.send(key.clone());
            self.cache.insert(key.clone(), Thumb::Loading);
        }
        match self.cache.get(&key) {
            Some(Thumb::Ready(pixmap)) => Some(pixmap),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn so_fotos() {
        assert!(is_picture(Path::new("/a/b.JPG")));
        assert!(is_picture(Path::new("x.png")));
        assert!(!is_picture(Path::new("x.txt")));
        assert!(!is_picture(Path::new("jpg")));
    }
}
