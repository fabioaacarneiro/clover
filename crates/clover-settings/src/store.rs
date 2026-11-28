//! O arquivo das Configurações (`settings.lua`) e a configuração em vigor.
//!
//! Cada mudança é gravada na hora (como no Windows 10, sem botão "Aplicar"); o clover
//! percebe em até 1 segundo. O que o `config.lua` define não dá para mudar aqui: ele
//! vence (decisão D15) — a tela mostra "Set in config.lua".

use std::collections::BTreeSet;
use std::path::PathBuf;

use clover_config::Config;
use clover_config::settings::{self, SettingValue, Settings};

pub struct Store {
    pub config_path: PathBuf,
    pub settings_path: PathBuf,
    /// As escolhas gravadas no `settings.lua`.
    settings: Settings,
    /// Os caminhos que o `config.lua` define.
    fixed: BTreeSet<String>,
    /// A configuração em vigor (padrões + settings + config), para mostrar os valores.
    pub config: Config,
    /// O último erro ao gravar (mostrado na tela).
    pub error: Option<String>,
}

impl Store {
    pub fn open() -> Self {
        let config_path = Config::default_path().unwrap_or_else(|| PathBuf::from("config.lua"));
        let settings_path = settings::settings_path(&config_path);
        let mut store = Store {
            settings: settings::read_file(&settings_path),
            fixed: settings::fixed_by_config(&config_path),
            config: Config::load_file(&config_path),
            config_path,
            settings_path,
            error: None,
        };
        store.refresh();
        store
    }

    /// Relê a configuração em vigor.
    fn refresh(&mut self) {
        self.config = Config::load_file(&self.config_path);
    }

    /// O `config.lua` define este caminho (ou algo acima dele, como a tabela inteira)?
    pub fn is_fixed(&self, path: &str) -> bool {
        self.fixed
            .iter()
            .any(|f| f == path || path.starts_with(&format!("{f}.")) || f.starts_with(&format!("{path}.")))
    }

    /// Grava uma escolha e relê a configuração.
    pub fn set(&mut self, path: &str, value: SettingValue) {
        if self.is_fixed(path) {
            return;
        }
        self.settings.insert(path.to_string(), value);
        self.error = settings::write_file(&self.settings_path, &self.settings)
            .err()
            .map(|e| e.to_string());
        self.refresh();
    }

    /// Tira do `settings.lua` tudo o que está em `prefix` (volta aos padrões).
    pub fn remove_prefix(&mut self, prefix: &str) {
        let inside = format!("{prefix}.");
        self.settings
            .retain(|path, _| path != prefix && !path.starts_with(&inside));
        self.error = settings::write_file(&self.settings_path, &self.settings)
            .err()
            .map(|e| e.to_string());
        self.refresh();
    }

    pub fn set_bool(&mut self, path: &str, value: bool) {
        self.set(path, SettingValue::Bool(value));
    }

    pub fn set_number(&mut self, path: &str, value: f64) {
        self.set(path, SettingValue::Number(value));
    }

    pub fn set_text(&mut self, path: &str, value: &str) {
        self.set(path, SettingValue::Text(value.to_string()));
    }

    pub fn set_list(&mut self, path: &str, value: Vec<String>) {
        self.set(path, SettingValue::List(value));
    }
}
