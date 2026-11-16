//! Execução das ações dos atalhos.

use olwm_config::{Action, Config, ModeArg, WmMode};

use crate::input::Bindings;
use crate::state::Olwm;

impl Olwm {
    pub fn run(&mut self, action: Action) {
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
            Action::MinimizeOrRestore => {
                if let Some(w) = self.focused_window() {
                    if crate::frame::is_maximized(&w) {
                        self.set_maximized(&w, false, None);
                    } else {
                        self.minimize(&w);
                    }
                }
            }
            Action::SwitchWindow { forward } => self.switch_window(forward),
            Action::LayoutMode(arg) => {
                self.mode = match (arg, self.mode) {
                    (ModeArg::Float, _) => WmMode::Float,
                    (ModeArg::Tiling, _) => WmMode::Tiling,
                    (ModeArg::Toggle, WmMode::Float) => WmMode::Tiling,
                    (ModeArg::Toggle, WmMode::Tiling) => WmMode::Float,
                };
                // O arranjo lado a lado chega na etapa 4; por ora só os atalhos mudam.
                tracing::info!("layout mode: {:?}", self.mode);
                self.key_mode = None;
            }
            Action::Mode(m) => {
                self.key_mode = (m != "default").then_some(m);
            }
            other => tracing::info!("action not implemented yet: {other:?}"),
        }
        self.dirty = true;
    }

    /// Alt+Tab simples (sem a tela de miniaturas ainda): passa o foco para a próxima
    /// janela, incluindo as minimizadas.
    fn switch_window(&mut self, forward: bool) {
        let mut order: Vec<_> = self.space.elements().rev().cloned().collect();
        order.extend(self.minimized.iter().cloned());
        if order.len() < 2 && self.minimized.is_empty() {
            return;
        }
        let target = if forward { order.get(1) } else { order.last() }.cloned();
        if let Some(w) = target {
            if self.minimized.contains(&w) {
                self.unminimize(&w);
            } else {
                self.focus_window(Some(&w));
            }
        }
    }

    /// Relê o `config.lua` (atalho `Mod+Shift+c` e, na etapa 1.5, ao salvar o arquivo).
    pub fn reload_config(&mut self) {
        let cfg = Config::load();
        let (bindings, errors) = Bindings::from_config(&cfg);
        for e in cfg.errors.iter().chain(errors.iter()) {
            tracing::warn!("config: {e}");
        }
        self.bindings = bindings;
        self.config = cfg;
        self.theme_generation += 1;
        tracing::info!("configuration reloaded");
    }
}
