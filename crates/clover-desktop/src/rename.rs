//! Renomear no lugar (F2), como no Windows: o campo abre com o nome **sem a extensão**
//! escolhido; a primeira tecla troca essa parte e mantém a extensão. O campo é
//! desenhado pelo `app.rs`; aqui ficam as regras (testadas).

use std::path::Path;

use clover_ui::TextEdit;
use clover_ui::input::apply_typing;

/// O aviso de nome repetido (o mesmo texto do Windows).
pub const NAME_TAKEN: &str = "There is already a file with the same name in this location";

/// Um renomear em andamento.
#[derive(Clone, Debug, PartialEq)]
pub struct Rename {
    /// O nome do arquivo antes (a chave do ícone).
    pub key: String,
    /// A parte que o usuário edita e a extensão que fica.
    pub base: String,
    pub extension: String,
    /// Nada digitado ainda: a parte `base` aparece escolhida e a primeira tecla a troca.
    pub fresh: bool,
    /// O aviso embaixo do campo (nome repetido).
    pub error: Option<String>,
}

impl Rename {
    /// Começa a renomear `name`. Pastas editam o nome inteiro; arquivos, sem a
    /// extensão (um nome que começa com "." não tem extensão).
    pub fn start(name: &str, is_dir: bool) -> Rename {
        let split = name.rfind('.').filter(|&dot| dot > 0 && !is_dir);
        let (base, extension) = match split {
            Some(dot) => (name[..dot].to_string(), name[dot..].to_string()),
            None => (name.to_string(), String::new()),
        };
        Rename {
            key: name.to_string(),
            base,
            extension,
            fresh: true,
            error: None,
        }
    }

    /// Aplica o que foi digitado neste quadro.
    pub fn type_text(&mut self, edits: &[TextEdit]) {
        if edits.is_empty() {
            return;
        }
        if self.fresh {
            // A parte escolhida some com a primeira tecla (letra ou Backspace).
            self.base.clear();
            self.fresh = false;
            let without_backspace: Vec<TextEdit> = edits
                .iter()
                .skip_while(|e| **e == TextEdit::Backspace)
                .cloned()
                .collect();
            apply_typing(&mut self.base, &without_backspace);
        } else {
            apply_typing(&mut self.base, edits);
        }
        self.error = None;
    }

    /// O nome novo, com a extensão.
    pub fn new_name(&self) -> String {
        format!("{}{}", self.base, self.extension)
    }
}

/// Confere o nome novo na pasta `dir`: `Ok(None)` = nada a fazer (igual ou vazio),
/// `Ok(Some(nome))` = pode renomear, `Err(aviso)` = não pode.
pub fn check(dir: &Path, old: &str, new: &str) -> Result<Option<String>, String> {
    let new = new.trim();
    if new.is_empty() || new == old {
        return Ok(None);
    }
    if new.contains('/') || new == "." || new == ".." {
        return Err("A file name can't contain the character /".into());
    }
    if dir.join(new).exists() {
        return Err(NAME_TAKEN.into());
    }
    Ok(Some(new.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert(text: &str) -> Vec<TextEdit> {
        vec![TextEdit::Insert(text.into())]
    }

    #[test]
    fn arquivo_sem_a_extensao() {
        let r = Rename::start("notes.txt", false);
        assert_eq!((r.base.as_str(), r.extension.as_str()), ("notes", ".txt"));
        let pasta = Rename::start("my.folder", true);
        assert_eq!(pasta.base, "my.folder");
        let oculto = Rename::start(".bashrc", false);
        assert_eq!(oculto.base, ".bashrc");
    }

    #[test]
    fn primeira_tecla_troca_o_nome_e_mantem_a_extensao() {
        let mut r = Rename::start("notes.txt", false);
        r.type_text(&insert("todo"));
        assert_eq!(r.new_name(), "todo.txt");
        r.type_text(&[TextEdit::Backspace]);
        assert_eq!(r.new_name(), "tod.txt");
        let mut r = Rename::start("notes.txt", false);
        r.type_text(&[TextEdit::Backspace]);
        assert_eq!(r.new_name(), ".txt");
    }

    #[test]
    fn confere_o_nome() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("a.txt"), "").unwrap();
        std::fs::write(dir.path().join("b.txt"), "").unwrap();
        assert_eq!(check(dir.path(), "a.txt", "a.txt"), Ok(None));
        assert_eq!(check(dir.path(), "a.txt", "  "), Ok(None));
        assert_eq!(check(dir.path(), "a.txt", "b.txt"), Err(NAME_TAKEN.into()));
        assert!(check(dir.path(), "a.txt", "x/y").is_err());
        assert_eq!(check(dir.path(), "a.txt", "c.txt"), Ok(Some("c.txt".into())));
    }
}
