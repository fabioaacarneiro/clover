//! Configuração do terminal do clover (regra 16): `~/.config/clover/terminal.lua`, ao
//! lado do `config.lua`. Como o `config.lua`, o arquivo **retorna uma tabela** e o
//! que faltar vem dos padrões:
//!
//! ```lua
//! return {
//!   font = "JetBrainsMono Nerd Font",
//!   font_size = 15,
//!   colors = { background = "#101010" },
//! }
//! ```
//!
//! Todas as opções estão no `terminal_template.lua` (o arquivo criado na primeira vez).

use std::path::{Path, PathBuf};

use mlua::{Lua, LuaSerdeExt, Value};
use serde::Deserialize;

use crate::Color;

/// O arquivo inicial, com todas as opções comentadas.
pub const TERMINAL_TEMPLATE: &str = include_str!("terminal_template.lua");

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalConfig {
    /// Família da fonte (`monospace` = a monoespaçada padrão do sistema). Para os
    /// ícones do nvim, uma Nerd Font (ex.: `JetBrainsMono Nerd Font`).
    pub font: String,
    /// Tamanho da fonte em pixels (na escala 1; telas HiDPI aumentam junto).
    pub font_size: f32,
    /// Altura da linha em relação ao tamanho da fonte.
    pub line_height: f32,
    /// Espaço entre a borda da janela e o texto (pontos).
    pub padding: u32,
    /// Tamanho inicial da janela, em caracteres.
    pub columns: u32,
    pub rows: u32,
    /// Quantas linhas o histórico guarda.
    pub history: usize,
    /// Linhas roladas por clique da rodinha.
    pub scroll_lines: usize,
    /// Programa a rodar (vazio = o shell do usuário, `$SHELL`).
    pub shell: String,
    /// Formato do cursor: `block`, `bar` ou `underline` (o programa pode trocar).
    pub cursor: String,
    /// Texto em negrito usa a versão clara das 8 cores básicas (como terminais antigos).
    pub bold_is_bright: bool,
    /// Ligaduras: sequências como `->`, `!=` e `===` viram um símbolo só, nas fontes
    /// que têm isso (JetBrains Mono, Fira Code...).
    pub ligatures: bool,
    pub colors: TerminalColors,
    /// Atalhos do terminal (`ctrl+shift+c`...). Ver [`TerminalKeys`].
    pub keys: TerminalKeys,
    /// Erros ao ler o arquivo (o terminal mostra os padrões e avisa).
    #[serde(skip)]
    pub errors: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalColors {
    pub foreground: Color,
    pub background: Color,
    pub cursor: Color,
    /// Fundo do texto selecionado.
    pub selection: Color,
    /// As 16 cores básicas: preto, vermelho, verde, amarelo, azul, magenta, ciano,
    /// branco e as versões claras, nessa ordem. Faltando alguma, vale o padrão.
    pub palette: Vec<Color>,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalKeys {
    pub copy: String,
    pub paste: String,
    pub font_bigger: String,
    pub font_smaller: String,
    pub font_reset: String,
    pub scroll_up: String,
    pub scroll_down: String,
    /// Abre outra janela do terminal na mesma pasta.
    pub new_window: String,
}

impl Default for TerminalConfig {
    fn default() -> Self {
        TerminalConfig {
            font: "monospace".into(),
            font_size: 15.0,
            line_height: 1.2,
            padding: 4,
            columns: 100,
            rows: 30,
            history: 10_000,
            scroll_lines: 3,
            shell: String::new(),
            cursor: "block".into(),
            bold_is_bright: false,
            ligatures: false,
            colors: TerminalColors::default(),
            keys: TerminalKeys::default(),
            errors: Vec::new(),
        }
    }
}

impl Default for TerminalColors {
    fn default() -> Self {
        TerminalColors {
            foreground: Color::hex(0xCCCCCC),
            background: Color::hex(0x0C0C0C),
            cursor: Color::hex(0xCCCCCC),
            selection: Color::hex(0x264F78),
            palette: Vec::new(),
        }
    }
}

impl Default for TerminalKeys {
    fn default() -> Self {
        TerminalKeys {
            copy: "ctrl+shift+c".into(),
            paste: "ctrl+shift+v".into(),
            font_bigger: "ctrl+plus".into(),
            font_smaller: "ctrl+minus".into(),
            font_reset: "ctrl+0".into(),
            scroll_up: "shift+page_up".into(),
            scroll_down: "shift+page_down".into(),
            new_window: "ctrl+shift+n".into(),
        }
    }
}

impl TerminalConfig {
    /// Onde fica o `terminal.lua`: `$CLOVER_TERMINAL_CONFIG`, ou ao lado do `config.lua`.
    pub fn default_path() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("CLOVER_TERMINAL_CONFIG") {
            return Some(PathBuf::from(p));
        }
        let config = crate::Config::default_path()?;
        Some(config.with_file_name("terminal.lua"))
    }

    /// Carrega do caminho padrão (sem arquivo: os padrões).
    pub fn load() -> Self {
        match Self::default_path() {
            Some(path) => Self::load_file(&path),
            None => Self::default(),
        }
    }

    pub fn load_file(path: &Path) -> Self {
        match std::fs::read_to_string(path) {
            Ok(src) => Self::load_str(&src, &path.display().to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => Self::with_error(format!("{}: {e}", path.display())),
        }
    }

    /// Carrega de um texto Lua (o `name` aparece nas mensagens de erro).
    pub fn load_str(src: &str, name: &str) -> Self {
        let lua = Lua::new();
        let value = match lua.load(src).set_name(format!("@{name}")).eval::<Value>() {
            Ok(value) => value,
            Err(e) => return Self::with_error(e.to_string()),
        };
        match value {
            Value::Nil => Self::default(),
            Value::Table(_) => match lua.from_value::<TerminalConfig>(value) {
                Ok(config) => config,
                Err(e) => Self::with_error(format!("{name}: {e}")),
            },
            other => Self::with_error(format!(
                "{name}: the file must return a table (got {})",
                other.type_name()
            )),
        }
    }

    fn with_error(message: String) -> Self {
        TerminalConfig {
            errors: vec![message],
            ..Self::default()
        }
    }

    /// Cria o `terminal.lua` comentado, se ainda não existir. Devolve se criou.
    pub fn write_default(path: &Path) -> std::io::Result<bool> {
        if path.exists() {
            return Ok(false);
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, TERMINAL_TEMPLATE)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sem_nada_valem_os_padroes() {
        assert_eq!(
            TerminalConfig::load_str("return {}", "t"),
            TerminalConfig::default()
        );
        assert_eq!(TerminalConfig::load_str("", "t"), TerminalConfig::default());
    }

    #[test]
    fn le_fonte_cores_e_atalhos() {
        let src = r##"return {
            font = "JetBrainsMono Nerd Font",
            font_size = 15,
            colors = { background = "#101010", palette = { "#000000", "#ff0000" } },
            keys = { copy = "ctrl+insert" },
        }"##;
        let config = TerminalConfig::load_str(src, "t");
        assert!(config.errors.is_empty(), "{:?}", config.errors);
        assert_eq!(config.font, "JetBrainsMono Nerd Font");
        assert_eq!(config.font_size, 15.0);
        assert_eq!(config.colors.background, Color::hex(0x101010));
        assert_eq!(config.colors.foreground, Color::hex(0xCCCCCC));
        assert_eq!(config.colors.palette.len(), 2);
        assert_eq!(config.keys.copy, "ctrl+insert");
        assert_eq!(config.keys.paste, "ctrl+shift+v");
    }

    #[test]
    fn erros_viram_mensagens_e_padroes() {
        let config = TerminalConfig::load_str("return { fnot = 1 }", "t");
        assert_eq!(config.font, "monospace");
        assert!(config.errors[0].contains("fnot"), "{:?}", config.errors);
        let config = TerminalConfig::load_str("return 5", "t");
        assert!(config.errors[0].contains("table"));
        let config = TerminalConfig::load_str("return {", "t");
        assert_eq!(config.errors.len(), 1);
    }

    #[test]
    fn o_modelo_e_valido_e_igual_aos_padroes() {
        let config = TerminalConfig::load_str(TERMINAL_TEMPLATE, "template");
        assert!(config.errors.is_empty(), "{:?}", config.errors);
        assert_eq!(config, TerminalConfig::default());
    }
}
