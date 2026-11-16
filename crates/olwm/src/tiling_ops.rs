//! Modo tiling no compositor: aplica a árvore de `tiling.rs` às janelas de verdade.
//!
//! O ciclo é sempre o mesmo: uma ação muda a árvore (inserir, mover, split...) e
//! depois [`Olwm::arrange`] pede o arranjo à árvore e manda cada janela para o seu
//! retângulo (posição no `Space` + tamanho pedido ao app por *configure*).

use olwm_config::{Action, Dir as KeyDir, Layout as KeyLayout, Split, WmMode};
use olwm_draw::deco::render_tile_title;
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::SolidColorRenderElement,
            },
            gles::GlesRenderer,
        },
    },
    desktop::{Window, WindowSurfaceType},
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Point, Rectangle, Scale, Transform},
};

use crate::decorations::{Hit, border_rects};
use crate::render::OlwmElement;
use crate::state::Olwm;
use crate::tiling::{self, Dir, Layout, Metrics, Rect};
use crate::window_data::{is_fullscreen, is_maximized, surface_origin, title_of, with_data};

/// Uma barra de título (ou aba) do tiling, pronta para desenhar.
pub struct TileTitle {
    pub rect: Rect,
    /// A janela que recebe o foco ao clicar (numa aba de container: a primeira dentro).
    pub target: Option<Window>,
    pub label: String,
    pub focused: bool,
    /// Desenho já feito: (escala, geração do tema, buffer, tamanho em pixels).
    drawn: Option<(f64, u64, MemoryRenderBuffer, (i32, i32))>,
}

/// Retângulo do `tiling.rs` → retângulo do Smithay.
fn to_rectangle(r: Rect) -> Rectangle<i32, Logical> {
    Rectangle::new((r.x, r.y).into(), (r.w, r.h).into())
}

fn to_tiling_dir(d: KeyDir) -> Dir {
    match d {
        KeyDir::Left => Dir::Left,
        KeyDir::Right => Dir::Right,
        KeyDir::Up => Dir::Up,
        KeyDir::Down => Dir::Down,
    }
}

fn id_of(w: &Window) -> u64 {
    with_data(w, |d| d.id)
}

/// Estados do xdg-shell que dizem ao app "você está encaixado nos quatro lados"
/// (os apps tiram sombras e cantos arredondados).
const TILED_STATES: [xdg_toplevel::State; 4] = [
    xdg_toplevel::State::TiledLeft,
    xdg_toplevel::State::TiledRight,
    xdg_toplevel::State::TiledTop,
    xdg_toplevel::State::TiledBottom,
];

/// Pede ao app um novo estado. Antes do primeiro *configure* o pedido fica guardado
/// e vai junto com ele (o xdg-shell não deixa mandar antes).
fn send_if_ready(w: &Window) {
    let Some(toplevel) = w.toplevel() else { return };
    if toplevel.is_initial_configure_sent() {
        toplevel.send_pending_configure();
    }
}

/// Posição e tamanho de uma janela que nunca esteve no float: 60% da área útil,
/// centralizada, e cada uma seguinte 30 pontos abaixo e à direita (cascata).
pub fn cascade_rect(area: Rectangle<i32, Logical>, index: i32, title: i32) -> Rectangle<i32, Logical> {
    let w = area.size.w * 6 / 10;
    let h = area.size.h * 6 / 10;
    let step = 30 * (index % 8);
    let x = area.loc.x + (area.size.w - w) / 2 + step;
    let y = area.loc.y + (area.size.h - h) / 2 + title / 2 + step;
    Rectangle::new((x, y).into(), (w, h).into())
}

impl Olwm {
    fn tiling_metrics(&self) -> Metrics {
        let t = &self.config.tiling;
        let title_height = if t.titlebars { t.title_height } else { 0 };
        Metrics {
            title_height,
            gap_inner: t.gaps_inner,
            gap_outer: t.gaps_outer,
        }
    }

    /// Manda cada janela do workspace ativo para o lugar dela na árvore.
    pub fn arrange(&mut self) {
        if self.mode != WmMode::Tiling {
            return;
        }
        let area = self.work_area_at(self.pointer_location);
        let area = Rect::new(area.loc.x, area.loc.y, area.size.w, area.size.h);
        let metrics = self.tiling_metrics();
        let arrangement = self.active_tree().arrange(area, metrics);
        let border = self.config.tiling.border_width;

        self.tile_frames.clear();
        for (id, rect) in &arrangement.windows {
            let Some(w) = self.window_by_id(*id) else { continue };
            // Em tela cheia: fica onde está (por cima de tudo), fora do arranjo.
            if is_fullscreen(&w) {
                continue;
            }
            let content = rect.shrink(border);
            if let Some(toplevel) = w.toplevel() {
                toplevel.with_pending_state(|s| {
                    s.size = Some((content.w, content.h).into());
                    s.states.unset(xdg_toplevel::State::Maximized);
                    s.states.unset(xdg_toplevel::State::Fullscreen);
                    for state in TILED_STATES {
                        s.states.set(state);
                    }
                });
            }
            send_if_ready(&w);
            self.space.map_element(w.clone(), (content.x, content.y), false);
            self.tile_frames.push((w, *rect));
        }
        // Janelas atrás de outra aba saem da tela.
        for id in &arrangement.hidden {
            if let Some(w) = self.window_by_id(*id) {
                self.space.unmap_elem(&w);
            }
        }
        self.update_tile_titles(&arrangement.titles);
        self.arrangement = arrangement;
        // Flutuantes e em tela cheia ficam por cima das lado a lado.
        for w in self.windows_on(self.active_workspace) {
            let on_top = with_data(&w, |d| d.floating) || is_fullscreen(&w);
            if on_top && self.space.element_location(&w).is_some() {
                self.space.raise_element(&w, false);
            }
        }
        self.dirty = true;
    }

    /// Guarda as barras de título novas, aproveitando o desenho das que não mudaram.
    fn update_tile_titles(&mut self, boxes: &[tiling::TitleBox]) {
        let mut old = std::mem::take(&mut self.tile_titles);
        for b in boxes {
            let (target, label) = match b.window {
                Some(id) => {
                    let w = self.window_by_id(id);
                    let label = w.as_ref().map(title_of).unwrap_or_default();
                    (w, label)
                }
                None => {
                    // Aba de um container: os títulos das janelas de dentro.
                    let windows: Vec<Window> =
                        b.inside.iter().filter_map(|id| self.window_by_id(*id)).collect();
                    let titles: Vec<String> = windows.iter().map(title_of).collect();
                    (windows.first().cloned(), titles.join(" | "))
                }
            };
            let same = old
                .iter()
                .position(|t| t.rect == b.rect && t.label == label && t.focused == b.focused);
            let drawn = same.and_then(|i| old.remove(i).drawn);
            self.tile_titles.push(TileTitle {
                rect: b.rect,
                target,
                label,
                focused: b.focused,
                drawn,
            });
        }
    }

    /// Foco do teclado = a janela em foco na árvore.
    pub fn apply_tree_focus(&mut self) {
        let focused = self.active_tree().focused_window();
        let window = focused.and_then(|id| self.window_by_id(id));
        self.focus_window(window.as_ref());
    }

    /// Uma janela nova no modo tiling: entra na árvore ao lado da que tem o foco.
    pub fn tile_new_window(&mut self, w: &Window) {
        let id = id_of(w);
        self.active_tree().insert(id);
        self.arrange();
    }

    /// Uma janela fechou: sai da árvore do workspace dela.
    pub fn tile_window_closed(&mut self, id: u64, workspace: u32) {
        self.workspace_mut(workspace).tree.remove(id);
        if workspace == self.active_workspace {
            self.arrange();
            self.apply_tree_focus();
        }
    }

    // ---------------------------------------------------------------------
    // Trocar de modo
    // ---------------------------------------------------------------------

    /// Float → tiling: guarda onde cada janela estava e põe todas na árvore.
    pub fn enter_tiling(&mut self) {
        let focused = self.focused_window();
        // Minimizar não existe no i3: todas voltam.
        self.minimized.clear();
        let layout = Layout::from_name(&self.config.tiling.default_layout);
        for ws in &mut self.workspaces {
            ws.tree = tiling::Tree::new(layout);
        }
        // Na ordem de empilhamento (de baixo para cima), como estavam na tela.
        let mut order: Vec<Window> = self.space.elements().cloned().collect();
        for w in &self.windows {
            if !order.contains(w) {
                order.push(w.clone());
            }
        }
        for w in &order {
            with_data(w, |d| d.floating = false);
            self.save_float_rect(w);
            let id = id_of(w);
            let workspace = with_data(w, |d| d.workspace);
            self.workspace_mut(workspace).tree.insert(id);
        }
        self.mode = WmMode::Tiling;
        if let Some(w) = focused {
            let id = id_of(&w);
            self.active_tree().focus_window(id);
        }
        self.arrange();
        self.apply_tree_focus();
    }

    /// Lembra posição e tamanho da janela no float (uma maximizada lembra o de antes).
    fn save_float_rect(&mut self, w: &Window) {
        let size = w.geometry().size;
        let loc = self
            .space
            .element_location(w)
            .or_else(|| with_data(w, |d| d.parked_at));
        let restore = with_data(w, |d| d.restore.take());
        let rect = match (is_maximized(w), restore, loc) {
            (true, Some(r), _) => Some(r),
            (_, _, Some(loc)) => Some(Rectangle::new(loc, size)),
            _ => None,
        };
        with_data(w, |d| d.float_rect = rect);
    }

    /// Tiling → float: cada janela volta para onde estava. As que abriram no tiling
    /// ganham um tamanho de janela comum, em cascata a partir do meio da tela.
    pub fn leave_tiling(&mut self) {
        let focused = self.focused_window();
        self.mode = WmMode::Float;
        self.tile_titles.clear();
        self.tile_frames.clear();
        let area = self.work_area_at(self.pointer_location);
        let mut cascade = 0;
        for w in self.windows.clone() {
            // Quem já flutuava no tiling fica onde está.
            let was_floating = with_data(&w, |d| std::mem::take(&mut d.floating));
            if was_floating && let Some(loc) = self.space.element_location(&w) {
                with_data(&w, |d| {
                    d.float_rect = Some(Rectangle::new(loc, w.geometry().size))
                });
            }
            let saved = with_data(&w, |d| d.float_rect.take());
            let rect = match saved {
                Some(r) => r,
                None => {
                    let r = cascade_rect(area, cascade, self.config.theme.title_height);
                    cascade += 1;
                    r
                }
            };
            if let Some(toplevel) = w.toplevel() {
                toplevel.with_pending_state(|s| {
                    for state in TILED_STATES {
                        s.states.unset(state);
                    }
                    s.size = Some(rect.size);
                });
            }
            send_if_ready(&w);
            with_data(&w, |d| d.placed = true);
            let on_screen = with_data(&w, |d| d.workspace) == self.active_workspace;
            if on_screen {
                self.space.map_element(w.clone(), rect.loc, false);
            } else {
                with_data(&w, |d| d.parked_at = Some(rect.loc));
            }
        }
        self.focus_window(focused.as_ref());
    }

    // ---------------------------------------------------------------------
    // Ações do i3
    // ---------------------------------------------------------------------

    /// Roda uma ação de tiling. Devolve `false` se a ação não é de tiling.
    pub fn run_tiling_action(&mut self, action: &Action) -> bool {
        match action {
            Action::Focus(d) => {
                let arrangement = self.arrangement.clone();
                self.active_tree().focus_dir(to_tiling_dir(*d), &arrangement);
            }
            Action::FloatingToggle => {
                self.toggle_floating();
                return true;
            }
            Action::FocusModeToggle => {
                self.toggle_focus_layer();
                return true;
            }
            Action::FocusParent => self.active_tree().focus_parent(),
            Action::FocusChild => self.active_tree().focus_child(),
            Action::Move(d) => self.active_tree().move_dir(to_tiling_dir(*d)),
            Action::Split(Split::Horizontal) => self.active_tree().split(Layout::SplitH),
            Action::Split(Split::Vertical) => self.active_tree().split(Layout::SplitV),
            Action::Split(Split::Toggle) => self.active_tree().split_toggle(),
            Action::Layout(KeyLayout::SplitH) => self.active_tree().set_layout(Layout::SplitH),
            Action::Layout(KeyLayout::SplitV) => self.active_tree().set_layout(Layout::SplitV),
            Action::Layout(KeyLayout::Tabbed) => self.active_tree().set_layout(Layout::Tabbed),
            Action::Layout(KeyLayout::Stacking) => self.active_tree().set_layout(Layout::Stacked),
            Action::Layout(KeyLayout::ToggleSplit) => self.active_tree().toggle_split_layout(),
            Action::Layout(KeyLayout::ToggleAll) => self.active_tree().cycle_layout(),
            Action::Resize { how, width, amount } => {
                let amount = match how {
                    olwm_config::Resize::Grow => *amount,
                    olwm_config::Resize::Shrink => -*amount,
                };
                let area = self.work_area_at(self.pointer_location);
                let area = Rect::new(area.loc.x, area.loc.y, area.size.w, area.size.h);
                self.active_tree().resize(*width, amount, area);
            }
            _ => return false,
        }
        self.arrange();
        self.apply_tree_focus();
        true
    }

    /// `floating toggle` (`Mod+Shift+space`): a janela sai da árvore e flutua com a
    /// moldura do Windows (no lugar e tamanho de antes, ou 60% da tela); de novo,
    /// volta para a árvore ao lado da janela em foco nela.
    pub fn toggle_floating(&mut self) {
        let Some(w) = self.focused_window() else { return };
        let id = id_of(&w);
        let floating = with_data(&w, |d| d.floating);
        if floating {
            with_data(&w, |d| {
                d.floating = false;
                d.float_rect = None;
            });
            self.active_tree().insert(id);
            self.arrange();
            self.focus_window(Some(&w));
            return;
        }
        self.active_tree().remove(id);
        let area = self.work_area_at(self.pointer_location);
        let rect = with_data(&w, |d| {
            d.floating = true;
            d.float_rect.take()
        })
        .unwrap_or_else(|| cascade_rect(area, 0, self.config.theme.title_height));
        if let Some(toplevel) = w.toplevel() {
            toplevel.with_pending_state(|s| {
                for state in TILED_STATES {
                    s.states.unset(state);
                }
                s.size = Some(rect.size);
            });
        }
        send_if_ready(&w);
        self.space.map_element(w.clone(), rect.loc, true);
        self.arrange();
        self.focus_window(Some(&w));
    }

    /// `focus mode_toggle` (`Mod+space`): pula o foco entre as flutuantes e as lado a lado.
    pub fn toggle_focus_layer(&mut self) {
        let focused_floats = self
            .focused_window()
            .is_some_and(|w| with_data(&w, |d| d.floating));
        if focused_floats {
            self.apply_tree_focus();
            return;
        }
        let top_floating = self
            .space
            .elements()
            .rev()
            .find(|w| with_data(w, |d| d.floating))
            .cloned();
        if let Some(w) = top_floating {
            self.focus_window(Some(&w));
        }
    }

    // ---------------------------------------------------------------------
    // Mouse e desenho
    // ---------------------------------------------------------------------

    /// O que há sob o mouse no modo tiling.
    pub fn tiling_frame_at(&self, p: Point<f64, Logical>) -> Option<(Window, Hit)> {
        for title in &self.tile_titles {
            if title.rect.contains(p.x, p.y) {
                return title.target.clone().map(|w| (w, Hit::Title));
            }
        }
        for w in self.space.elements().rev() {
            let Some(loc) = self.space.element_location(w) else {
                continue;
            };
            let origin = surface_origin(w, loc).to_f64();
            if w.surface_under(p - origin, WindowSurfaceType::POPUP).is_some() {
                return Some((w.clone(), Hit::Content));
            }
            if Rectangle::new(loc, w.geometry().size).to_f64().contains(p) {
                return Some((w.clone(), Hit::Content));
            }
        }
        // Na borda de uma janela: o clique só dá o foco.
        for (w, rect) in &self.tile_frames {
            if rect.contains(p.x, p.y) {
                return Some((w.clone(), Hit::Title));
            }
        }
        None
    }

    /// Bordas das janelas lado a lado e as barras de título / abas.
    pub fn tiling_elements(&mut self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<OlwmElement>) {
        let focused = self.focused_window();
        let border = self.config.tiling.border_width;
        let colors = self.config.theme.colors.clone();
        if border > 0 {
            for (w, rect) in &self.tile_frames {
                let color = if Some(w) == focused.as_ref() {
                    colors.tiling_focused
                } else {
                    colors.tiling_unfocused
                };
                // `rect` já é a área da janela sem a barra de título; a borda fica nela.
                let frame = *rect;
                with_data(w, |d| {
                    for (buffer, r) in d
                        .tile_borders
                        .iter_mut()
                        .zip(border_rects(to_rectangle(frame), border))
                    {
                        buffer.update(r.size, color.to_f32());
                        let pos = r.loc.to_physical_precise_round(Scale::from(scale));
                        out.push(
                            SolidColorRenderElement::from_buffer(buffer, pos, scale, 1.0, Kind::Unspecified)
                                .into(),
                        );
                    }
                });
            }
        }

        let Olwm {
            tile_titles,
            text,
            config,
            theme_generation,
            ..
        } = self;
        for title in tile_titles.iter_mut() {
            let fresh = matches!(&title.drawn, Some((s, g, _, _)) if *s == scale && *g == *theme_generation);
            if !fresh {
                let pm = render_tile_title(
                    text,
                    &config.theme,
                    title.rect.w,
                    title.rect.h,
                    scale,
                    &title.label,
                    title.focused,
                );
                let px = (pm.width() as i32, pm.height() as i32);
                let buffer = MemoryRenderBuffer::from_slice(
                    pm.data(),
                    Fourcc::Abgr8888,
                    px,
                    1,
                    Transform::Normal,
                    None,
                );
                title.drawn = Some((scale, *theme_generation, buffer, px));
            }
            let Some((_, _, buffer, px)) = &title.drawn else {
                continue;
            };
            let loc = Point::<i32, Logical>::from((title.rect.x, title.rect.y))
                .to_f64()
                .to_physical(scale);
            let src = Rectangle::from_size((px.0 as f64, px.1 as f64).into());
            let size = (title.rect.w, title.rect.h).into();
            match MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                loc,
                buffer,
                None,
                Some(src),
                Some(size),
                Kind::Unspecified,
            ) {
                Ok(e) => out.push(e.into()),
                Err(e) => tracing::warn!("tile title upload failed: {e:?}"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cascade() {
        let area = Rectangle::new((0, 0).into(), (1000, 800).into());
        let first = cascade_rect(area, 0, 30);
        assert_eq!(first, Rectangle::new((200, 175).into(), (600, 480).into()));
        let second = cascade_rect(area, 1, 30);
        assert_eq!(second.loc, Point::from((230, 205)));
        assert_eq!(second.size, first.size);
    }
}
