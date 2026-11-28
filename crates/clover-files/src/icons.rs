//! Os ícones do tema (Win11-dark por padrão) já no tamanho da tela, lidos uma vez só.
//!
//! Pede-se uma lista de nomes (do mais específico ao genérico, ver `kinds.rs`); vale o
//! primeiro que o tema tiver. Sem tema instalado, `None`: a tela usa os ícones
//! desenhados por código.

use std::collections::HashMap;
use std::path::PathBuf;

use clover_draw::Pixmap;

pub struct Icons {
    theme: String,
    dirs: Vec<PathBuf>,
    /// (nome, pixels) → a imagem (`None` = o tema não tem).
    cache: HashMap<(String, u32), Option<Pixmap>>,
}

impl Icons {
    pub fn new(theme: String) -> Icons {
        Icons {
            theme,
            dirs: clover_apps::data_dirs(),
            cache: HashMap::new(),
        }
    }

    /// O primeiro ícone de `names` que existe, com `px` pixels.
    pub fn get(&mut self, names: &[&str], px: u32) -> Option<&Pixmap> {
        let found = names.iter().find(|name| self.load(name, px))?;
        self.cache.get(&(found.to_string(), px)).and_then(Option::as_ref)
    }

    /// Lê o ícone (se ainda não leu). Devolve se ele existe.
    fn load(&mut self, name: &str, px: u32) -> bool {
        let key = (name.to_string(), px);
        if !self.cache.contains_key(&key) {
            // Pede o tamanho 48: nos temas sem essa pasta (o Win11) vem o vetor, que é
            // colorido; as pastas de 16 px de alguns temas são símbolos escuros, feitos
            // para fundo claro.
            let path = clover_apps::find_icon(name, 48, &self.theme, &self.dirs);
            let pixmap = path.and_then(|p| clover_draw::image::load_icon(&p, px));
            self.cache.insert(key.clone(), pixmap);
        }
        self.cache.get(&key).is_some_and(Option::is_some)
    }
}
