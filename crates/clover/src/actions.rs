//! Execução das ações dos atalhos.

use clover_config::{Action, Config, Dir, KeyMode, ModeArg, WmMode};

use crate::bindings::Bindings;
use crate::snap::SnapZone;
use crate::state::Clover;

impl Clover {
    pub fn run(&mut self, action: Action) {
        if self.mode == WmMode::Tiling && self.run_tiling_action(&action) {
            return;
        }
        match action {
            Action::Nop => {}
            Action::Exec(cmd) => self.spawn(&cmd),
            Action::Kill => {
                if let Some(w) = self.focused_window() {
                    self.close(&w);
                }
            }
            Action::Exit => {
                tracing::info!("exit requested");
                self.loop_signal.stop();
            }
            Action::Reload => self.reload_config(),
            Action::MaximizeToggle => {
                if let Some(w) = self.focused_window() {
                    self.toggle_maximize(&w);
                }
            }
            Action::Minimize => {
                if let Some(w) = self.focused_window() {
                    self.minimize(&w);
                }
            }
            Action::Snap(dir) => {
                if let Some(w) = self.focused_window() {
                    match dir {
                        Dir::Left => self.snap_by_key(&w, SnapZone::Left),
                        Dir::Right => self.snap_by_key(&w, SnapZone::Right),
                        Dir::Up => self.set_maximized(&w, true, None),
                        Dir::Down => self.run(Action::MinimizeOrRestore),
                    }
                }
            }
            Action::MinimizeOrRestore => {
                if let Some(w) = self.focused_window() {
                    if self.unsnap_window(&w, None) {
                        // Estava encaixada: voltou ao tamanho de antes.
                    } else if crate::window_data::is_maximized(&w) {
                        self.set_maximized(&w, false, None);
                    } else {
                        self.minimize(&w);
                    }
                }
            }
            Action::SwitchWindow { forward } => self.switch_window(forward),
            Action::ShowDesktop => self.toggle_show_desktop(),
            Action::Lock => self.lock_screen(),
            Action::FullscreenToggle => {
                if let Some(w) = self.focused_window() {
                    let on = !crate::window_data::is_fullscreen(&w);
                    self.set_fullscreen(&w, on);
                }
            }
            Action::StartMenu => self.toggle_start_menu(),
            Action::LayoutMode(arg) => {
                let target = match (arg, self.mode) {
                    (ModeArg::Float, _) => WmMode::Float,
                    (ModeArg::Tiling, _) => WmMode::Tiling,
                    (ModeArg::Toggle, WmMode::Float) => WmMode::Tiling,
                    (ModeArg::Toggle, WmMode::Tiling) => WmMode::Float,
                };
                self.key_mode = KeyMode::Default;
                match (self.mode, target) {
                    (WmMode::Float, WmMode::Tiling) => self.enter_tiling(),
                    (WmMode::Tiling, WmMode::Float) => self.leave_tiling(),
                    _ => {}
                }
                tracing::info!("layout mode: {:?}", self.mode);
            }
            Action::Workspace(name) => match workspace_number(&name) {
                Some(n) => self.switch_workspace(n),
                None => tracing::warn!("workspace '{name}': only numbers 1-10 are supported"),
            },
            Action::WorkspaceNext => self.switch_workspace_relative(true),
            Action::WorkspacePrev => self.switch_workspace_relative(false),
            Action::MoveToWorkspace(name) => match workspace_number(&name) {
                Some(n) => self.move_to_workspace(n),
                None => tracing::warn!("workspace '{name}': only numbers 1-10 are supported"),
            },
            Action::Mode(mode) => self.key_mode = mode,
            Action::Volume(arg) => self.volume_key(arg),
            Action::MicMute => self.mic_mute_key(),
            Action::Media(arg) => self.media_key(arg),
            Action::Brightness(arg) => self.brightness_key(arg),
            Action::Screenshot(kind) => self.request_screenshot(kind),
            other => tracing::info!("action not implemented yet: {other:?}"),
        }
        self.dirty = true;
    }

    /// Relê o `config.lua` (atalho `Mod+Shift+c` e, na etapa 1.5, ao salvar o arquivo).
    pub fn reload_config(&mut self) {
        // Relê o mesmo arquivo de antes (mesmo que o CLOVER_CONFIG tenha mudado depois).
        let cfg = match &self.config.path {
            Some(path) => Config::load_file(path),
            None => Config::load(),
        };
        let (bindings, errors) = Bindings::from_config(&cfg);
        for e in cfg.errors.iter().chain(errors.iter()) {
            tracing::warn!("config: {e}");
        }
        self.bindings = bindings;
        self.config = cfg;
        self.apply_keyboard_config();
        self.desktop_entries = clover_apps::desktop_entries(&clover_apps::data_dirs());
        self.icon_cache.clear();
        self.forget_wallpapers();
        self.theme_generation += 1;
        // O backend da sessão de verdade reaplica monitores, mouse e touchpad.
        self.config_reloaded = true;
        self.arrange();
        tracing::info!("configuration reloaded");
    }
}

/// `"3"` → 3. Só números (o i3 aceita nomes; o clover por enquanto não).
fn workspace_number(name: &str) -> Option<u32> {
    name.parse::<u32>().ok().filter(|n| *n >= 1)
}
