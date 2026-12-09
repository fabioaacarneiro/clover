//! As opções do gerenciador (Tools → Options, como no Explorer++), gravadas no
//! `settings.lua` (decisão D15: o `config.lua` do usuário nunca é reescrito; o que
//! ele define vence e não muda por aqui). As partes da janela ligadas e desligadas
//! pelo menu View também são lembradas assim.

use clover_config::Config;
use clover_config::settings::{self, SettingValue};
use clover_ui::Ui;

use crate::app::Explorer;
use crate::choices::choice_row;

/// Os lugares onde a janela pode abrir (a opção `files.start`).
const START_PLACES: [(&str, &str); 2] = [("this_pc", "This PC"), ("home", "Home")];

/// As opções da caixa.
#[derive(Clone, Debug, PartialEq)]
pub struct Options {
    /// O lugar em `START_PLACES`.
    pub start: usize,
    pub restore_tabs: bool,
    pub show_hidden: bool,
    pub toolbar: bool,
    pub address_bar: bool,
    pub bookmarks_bar: bool,
    pub drives_bar: bool,
    pub application_bar: bool,
    pub folders: bool,
    pub display_window: bool,
    pub status_bar: bool,
}

impl Options {
    /// Cada opção com o caminho dela no config (`files.toolbar`).
    pub fn to_settings(&self) -> Vec<(&'static str, SettingValue)> {
        let start = START_PLACES[self.start.min(START_PLACES.len() - 1)].0;
        let flags = [
            ("files.restore_tabs", self.restore_tabs),
            ("files.show_hidden", self.show_hidden),
            ("files.toolbar", self.toolbar),
            ("files.address_bar", self.address_bar),
            ("files.bookmarks_bar", self.bookmarks_bar),
            ("files.drives_bar", self.drives_bar),
            ("files.application_bar", self.application_bar),
            ("files.folders", self.folders),
            ("files.display_window", self.display_window),
            ("files.status_bar", self.status_bar),
        ];
        let mut out = vec![("files.start", SettingValue::Text(start.to_string()))];
        for (path, value) in flags {
            out.push((path, SettingValue::Bool(value)));
        }
        out
    }
}

/// As opções que mudaram de `before` para `after`.
pub fn changed_settings(before: &Options, after: &Options) -> Vec<(&'static str, SettingValue)> {
    let old = before.to_settings();
    let mut changed = Vec::new();
    for (index, (path, value)) in after.to_settings().into_iter().enumerate() {
        if old[index].1 != value {
            changed.push((path, value));
        }
    }
    changed
}

/// A caixa Options: as opções como estavam ao abrir e as editadas.
pub struct OptionsDialog {
    before: Options,
    options: Options,
}

impl Explorer {
    /// As opções como estão agora (a janela) e no config (onde abre, abas).
    fn current_options(&self) -> Options {
        let config = Config::load();
        let start = START_PLACES
            .iter()
            .position(|(id, _)| *id == config.files.start)
            .unwrap_or(0);
        Options {
            start,
            restore_tabs: config.files.restore_tabs,
            show_hidden: self.show_hidden,
            toolbar: self.layout.toolbar,
            address_bar: self.layout.address_bar,
            bookmarks_bar: self.layout.bookmarks_bar,
            drives_bar: self.layout.drives_bar,
            application_bar: self.layout.application_bar,
            folders: self.layout.folders,
            display_window: self.layout.display_window,
            status_bar: self.layout.status_bar,
        }
    }

    pub fn open_options(&mut self) {
        let options = self.current_options();
        self.options_dialog = Some(OptionsDialog {
            before: options.clone(),
            options,
        });
    }

    /// O OK da caixa: muda a janela e grava o que mudou.
    fn apply_options(&mut self, before: &Options, options: &Options) {
        let hidden_changed = self.show_hidden != options.show_hidden;
        self.show_hidden = options.show_hidden;
        self.layout.toolbar = options.toolbar;
        self.layout.address_bar = options.address_bar;
        self.layout.bookmarks_bar = options.bookmarks_bar;
        self.layout.drives_bar = options.drives_bar;
        self.layout.application_bar = options.application_bar;
        self.layout.folders = options.folders;
        self.layout.display_window = options.display_window;
        self.layout.status_bar = options.status_bar;
        if hidden_changed {
            self.reload();
        }
        let mut fixed = Vec::new();
        for (path, value) in changed_settings(before, options) {
            if !self.save_setting(path, value) {
                fixed.push(path);
            }
        }
        if !fixed.is_empty() {
            self.message = Some(format!("Set in config.lua (not saved): {}", fixed.join(", ")));
        }
    }

    /// Lembra uma parte da janela ligada ou desligada pelo menu View (`toolbar` →
    /// `files.toolbar`).
    pub fn remember(&mut self, name: &str, on: bool) {
        self.save_setting(&format!("files.{name}"), SettingValue::Bool(on));
    }

    /// Grava uma opção no `settings.lua`. Devolve `false` se o `config.lua` a define
    /// (aí ela vale só até fechar a janela).
    pub fn save_setting(&mut self, path: &str, value: SettingValue) -> bool {
        let Some(config_path) = Config::default_path() else {
            return true;
        };
        match settings::save_one(&config_path, path, value) {
            Ok(saved) => saved,
            Err(e) => {
                self.message = Some(format!("Cannot save the options: {e}"));
                true
            }
        }
    }
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.options_dialog.take() else {
        return;
    };
    let mut done = false;
    let mut cancelled = false;
    let close = ui.dialog("Options", 440.0, 520.0, |ui| {
        let options = &mut dialog.options;
        ui.label("Open new windows in:");
        let places: Vec<&str> = START_PLACES.iter().map(|(_, label)| *label).collect();
        choice_row(ui, &places, &mut options.start);
        ui.checkbox("Open with the tabs from last time", &mut options.restore_tabs);
        ui.checkbox("Show hidden files", &mut options.show_hidden);
        ui.space(6.0);
        ui.label("Show:");
        ui.checkbox("Main toolbar", &mut options.toolbar);
        ui.checkbox("Address bar", &mut options.address_bar);
        ui.checkbox("Bookmarks toolbar", &mut options.bookmarks_bar);
        ui.checkbox("Drives toolbar", &mut options.drives_bar);
        ui.checkbox("Application toolbar", &mut options.application_bar);
        ui.checkbox("Folders", &mut options.folders);
        ui.checkbox("Display window", &mut options.display_window);
        ui.checkbox("Status bar", &mut options.status_bar);
        ui.space(6.0);
        ui.row(|ui| {
            if ui.accent_button("OK").clicked {
                done = true;
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if done {
        explorer.apply_options(&dialog.before, &dialog.options);
    } else if !(cancelled || close) {
        explorer.options_dialog = Some(dialog);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Options {
        Options {
            start: 0,
            restore_tabs: true,
            show_hidden: false,
            toolbar: true,
            address_bar: true,
            bookmarks_bar: false,
            drives_bar: false,
            application_bar: false,
            folders: true,
            display_window: true,
            status_bar: true,
        }
    }

    #[test]
    fn so_o_que_mudou_e_gravado() {
        let before = options();
        assert!(changed_settings(&before, &before).is_empty());
        let mut after = before.clone();
        after.start = 1;
        after.drives_bar = true;
        let changed = changed_settings(&before, &after);
        assert_eq!(
            changed,
            vec![
                ("files.start", SettingValue::Text("home".into())),
                ("files.drives_bar", SettingValue::Bool(true)),
            ]
        );
    }

    #[test]
    fn nomes_batem_com_o_config() {
        // Tudo ao contrário dos padrões, gravado e lido de volta pelo config: um nome
        // errado ficaria com o padrão.
        let mut all = options();
        all.start = 1;
        all.restore_tabs = false;
        all.show_hidden = true;
        all.toolbar = false;
        all.address_bar = false;
        all.bookmarks_bar = true;
        all.drives_bar = true;
        all.application_bar = true;
        all.folders = false;
        all.display_window = false;
        all.status_bar = false;
        let dir = tempfile::tempdir().unwrap();
        let config_path = dir.path().join("config.lua");
        let mut written = settings::Settings::new();
        for (path, value) in all.to_settings() {
            written.insert(path.to_string(), value);
        }
        settings::write_file(&settings::settings_path(&config_path), &written).unwrap();
        let files = Config::load_file(&config_path).files;
        assert_eq!(files.start, "home");
        assert!(!files.restore_tabs && files.show_hidden);
        assert!(!files.toolbar && !files.address_bar && !files.folders);
        assert!(!files.display_window && !files.status_bar);
        assert!(files.bookmarks_bar && files.drives_bar && files.application_bar);
    }
}
