//! Workspaces (áreas de trabalho): cada janela pertence a um, numerado de 1 a 10
//! como no i3. Só as janelas do workspace ativo ficam na tela (no `Space`).
//!
//! Valem nos dois modos: no float funcionam como as "áreas de trabalho virtuais"
//! do Windows 10.

use smithay::desktop::Window;

use crate::decorations::frame_sizes;
use crate::float_ops::centered;
use crate::state::Clover;
use crate::tiling::{Layout, Tree};
use crate::window_data::with_data;
use clover_config::WmMode;

/// No tiling, a janela fica fora da árvore (flutuante ou em tela cheia): quem a põe
/// na tela é o lugar guardado, não o arranjo.
fn stays_out_of_tree(w: &Window) -> bool {
    with_data(w, |d| d.floating) || crate::window_data::is_fullscreen(w)
}

/// Um workspace e a árvore do tiling dele.
pub struct Workspace {
    pub number: u32,
    pub tree: Tree,
}

impl Clover {
    /// O workspace `number`, criado se ainda não existir.
    pub fn workspace_mut(&mut self, number: u32) -> &mut Workspace {
        let index = match self.workspaces.iter().position(|ws| ws.number == number) {
            Some(index) => index,
            None => {
                let layout = Layout::from_name(&self.config.tiling.default_layout);
                self.workspaces.push(Workspace {
                    number,
                    tree: Tree::new(layout),
                });
                self.workspaces.sort_by_key(|ws| ws.number);
                self.workspaces
                    .iter()
                    .position(|ws| ws.number == number)
                    .expect("acabou de entrar")
            }
        };
        &mut self.workspaces[index]
    }

    /// A árvore do workspace ativo.
    pub fn active_tree(&mut self) -> &mut Tree {
        let number = self.active_workspace;
        &mut self.workspace_mut(number).tree
    }

    /// Todas as janelas de um workspace (também as minimizadas).
    pub fn windows_on(&self, number: u32) -> Vec<Window> {
        self.windows
            .iter()
            .filter(|w| with_data(w, |d| d.workspace) == number)
            .cloned()
            .collect()
    }

    /// A janela com este número (o da árvore do tiling).
    pub fn window_by_id(&self, id: u64) -> Option<Window> {
        self.windows
            .iter()
            .find(|w| with_data(w, |d| d.id) == id)
            .cloned()
    }

    /// `workspace N`: esconde as janelas do atual e mostra as do outro.
    pub fn switch_workspace(&mut self, number: u32) {
        if number == self.active_workspace {
            return;
        }
        for w in self.windows_on(self.active_workspace) {
            self.park(&w);
        }
        self.active_workspace = number;
        self.workspace_mut(number);
        self.drop_empty_workspaces();
        tracing::info!("workspace {number}");

        match self.mode {
            WmMode::Tiling => {
                // As flutuantes e as em tela cheia não estão na árvore: o `arrange`
                // não as põe de volta, então voltam aqui (no lugar onde estavam).
                for w in self.windows_on(number) {
                    if stays_out_of_tree(&w) {
                        self.unpark(&w);
                    }
                }
                self.arrange();
                self.apply_tree_focus();
            }
            WmMode::Float => {
                for w in self.windows_on(number) {
                    self.unpark(&w);
                }
                self.focus_topmost();
            }
        }
    }

    /// `workspace next`/`prev`: o vizinho entre os que existem (dá a volta).
    pub fn switch_workspace_relative(&mut self, forward: bool) {
        let numbers: Vec<u32> = self.workspaces.iter().map(|ws| ws.number).collect();
        let Some(current) = numbers.iter().position(|n| *n == self.active_workspace) else {
            return;
        };
        let next = if forward {
            (current + 1) % numbers.len()
        } else {
            (current + numbers.len() - 1) % numbers.len()
        };
        self.switch_workspace(numbers[next]);
    }

    /// `move container to workspace N`: leva a janela em foco para outro workspace.
    pub fn move_to_workspace(&mut self, number: u32) {
        let Some(w) = self.focused_window() else { return };
        if number == self.active_workspace {
            return;
        }
        let id = with_data(&w, |d| d.id);
        self.park(&w);
        with_data(&w, |d| d.workspace = number);
        if self.mode == WmMode::Tiling {
            self.active_tree().remove(id);
            self.workspace_mut(number).tree.insert(id);
            self.arrange();
            self.apply_tree_focus();
        } else {
            self.focus_topmost();
        }
    }

    /// Tira a janela da tela, guardando onde estava (no modo float, e no tiling as
    /// que ficam fora da árvore: flutuantes e em tela cheia).
    fn park(&mut self, w: &Window) {
        if let Some(loc) = self.space.element_location(w) {
            if self.mode == WmMode::Float || stays_out_of_tree(w) {
                with_data(w, |d| d.parked_at = Some(loc));
            }
            self.space.unmap_elem(w);
        }
    }

    /// Põe de volta na tela uma janela guardada (minimizadas ficam fora).
    fn unpark(&mut self, w: &Window) {
        if self.minimized.contains(w) {
            return;
        }
        let loc = match with_data(w, |d| d.parked_at.take()) {
            Some(loc) => loc,
            None => {
                let area = self.work_area_at(self.pointer_location);
                let s = frame_sizes(w, &self.config.theme);
                centered(area, w.geometry().size, s.title, s.border)
            }
        };
        self.space.map_element(w.clone(), loc, false);
    }

    /// Workspaces vazios somem (menos o ativo), como no i3.
    fn drop_empty_workspaces(&mut self) {
        let active = self.active_workspace;
        let used: Vec<u32> = self
            .windows
            .iter()
            .map(|w| with_data(w, |d| d.workspace))
            .collect();
        self.workspaces
            .retain(|ws| ws.number == active || used.contains(&ws.number));
    }
}
