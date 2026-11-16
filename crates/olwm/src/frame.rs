//! Moldura das janelas no modo float: barra de título do Windows 10 desenhada pelo
//! servidor, borda de 1 px e a faixa invisível de redimensionar.
//!
//! O `Space` guarda a posição do **conteúdo** (a área do app). A barra fica logo
//! acima dele e a borda em volta dos dois.

use std::cell::RefCell;

use olwm_config::Theme;
use olwm_draw::deco::{self, Button, TitleState};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
                solid::{SolidColorBuffer, SolidColorRenderElement},
            },
            gles::GlesRenderer,
        },
    },
    desktop::{Window, space::SpaceElement},
    reexports::wayland_protocols::xdg::{
        decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode,
        shell::server::xdg_toplevel,
    },
    utils::{Logical, Point, Rectangle, Scale, Size, Transform},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use crate::grabs::ResizeEdge;
use crate::render::OlwmElement;
use crate::state::Olwm;

/// Estado do olwm guardado em cada janela.
#[derive(Default)]
pub struct WinData {
    /// Já recebeu a posição inicial (no primeiro quadro com tamanho).
    pub placed: bool,
    /// Maximizada: posição e tamanho do conteúdo para restaurar.
    pub restore: Option<Rectangle<i32, Logical>>,
    /// Onde estava ao ser minimizada (volta para o mesmo lugar).
    pub minimized_at: Option<Point<i32, Logical>>,
    /// Redimensionando por cima/esquerda: a posição acompanha o novo tamanho.
    pub resize: ResizeState,
    deco: Option<DecoCache>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ResizeState {
    #[default]
    Idle,
    Resizing {
        edges: ResizeEdge,
        initial: Rectangle<i32, Logical>,
    },
    /// Soltou o mouse: falta o último quadro do app no tamanho final.
    WaitingLastCommit {
        edges: ResizeEdge,
        initial: Rectangle<i32, Logical>,
    },
}

/// Barra de título já desenhada e as bordas (refeitas só quando algo muda).
struct DecoCache {
    key: DecoKey,
    title: MemoryRenderBuffer,
    /// Tamanho da barra em pixels (o buffer é desenhado já na escala da tela).
    title_px: (i32, i32),
    borders: [SolidColorBuffer; 4],
}

#[derive(Clone, Debug, PartialEq)]
struct DecoKey {
    width: i32,
    scale: f64,
    title: String,
    active: bool,
    maximized: bool,
    hover: Option<Button>,
    pressed: Option<Button>,
    generation: u64,
}

/// Lê/escreve os dados do olwm numa janela.
pub fn with_data<T>(w: &Window, f: impl FnOnce(&mut WinData) -> T) -> T {
    let cell = w.user_data().get_or_insert(|| RefCell::new(WinData::default()));
    f(&mut cell.borrow_mut())
}

/// A janela usa a barra de título do servidor (o app aceitou o xdg-decoration).
pub fn has_ssd(w: &Window) -> bool {
    w.toplevel().is_some_and(|t| {
        t.with_pending_state(|s| s.decoration_mode) == Some(DecorationMode::ServerSide)
            || t.current_state().decoration_mode == Some(DecorationMode::ServerSide)
    })
}

pub fn is_maximized(w: &Window) -> bool {
    w.toplevel()
        .is_some_and(|t| t.current_state().states.contains(xdg_toplevel::State::Maximized))
}

pub fn title_of(w: &Window) -> String {
    let Some(t) = w.toplevel() else {
        return String::new();
    };
    with_states(t.wl_surface(), |states| {
        states
            .data_map
            .get::<XdgToplevelSurfaceData>()
            .and_then(|d| d.lock().ok().and_then(|d| d.title.clone()))
            .unwrap_or_default()
    })
}

/// Altura da barra e largura da borda desta janela (zero sem barra do servidor).
pub fn deco_sizes(w: &Window, theme: &Theme) -> (i32, i32) {
    if !has_ssd(w) {
        return (0, 0);
    }
    let border = if is_maximized(w) { 0 } else { theme.border_width };
    (theme.title_height, border)
}

/// Retângulo externo (borda + barra + conteúdo) de uma janela no `space`.
pub fn outer_rect(
    space_loc: Point<i32, Logical>,
    size: Size<i32, Logical>,
    t: i32,
    b: i32,
) -> Rectangle<i32, Logical> {
    Rectangle::new(
        (space_loc.x - b, space_loc.y - t - b).into(),
        (size.w + 2 * b, size.h + t + 2 * b).into(),
    )
}

/// Onde o mouse está em relação a uma janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Content,
    Title,
    Button(Button),
    Edge(ResizeEdge),
}

/// O que há em `p` numa janela com o conteúdo em `rect`: `t` = barra, `b` = borda,
/// `m` = faixa de redimensionar (fora da borda). Puro, para testar.
pub fn hit_test(
    p: Point<f64, Logical>,
    rect: Rectangle<i32, Logical>,
    t: i32,
    b: i32,
    m: i32,
    resizable: bool,
    theme: &Theme,
) -> Option<Hit> {
    let outer = outer_rect(rect.loc, rect.size, t, b);
    let grab = if resizable { m.max(b) } else { 0 };
    let zone = Rectangle::new(
        (outer.loc.x - (grab - b).max(0), outer.loc.y - (grab - b).max(0)).into(),
        (
            outer.size.w + 2 * (grab - b).max(0),
            outer.size.h + 2 * (grab - b).max(0),
        )
            .into(),
    );
    if !zone.to_f64().contains(p) {
        return None;
    }
    if rect.to_f64().contains(p) {
        return Some(Hit::Content);
    }
    // Barra de título (o topo da borda também conta para redimensionar).
    let title = Rectangle::new((rect.loc.x, rect.loc.y - t).into(), (rect.size.w, t).into());
    let corner = 16.0_f64.min(rect.size.w as f64 / 4.0);
    if title.to_f64().contains(p) {
        let in_top_strip = resizable && p.y < (title.loc.y + 4.min(t)) as f64 && b > 0;
        if !in_top_strip {
            let x = p.x - title.loc.x as f64;
            let y = p.y - title.loc.y as f64;
            return Some(match deco::hit(rect.size.w, x, y, theme) {
                Some(btn) => Hit::Button(btn),
                None => Hit::Title,
            });
        }
    }
    if !resizable {
        return Some(Hit::Title);
    }
    let mut edges = ResizeEdge::empty();
    let (ox, oy) = (outer.loc.x as f64, outer.loc.y as f64);
    let (ow, oh) = (outer.size.w as f64, outer.size.h as f64);
    let near = (b.max(4)) as f64;
    if p.x < ox + near || p.x < ox + corner && (p.y < oy + corner || p.y > oy + oh - corner) {
        edges |= ResizeEdge::LEFT;
    }
    if p.x >= ox + ow - near || p.x >= ox + ow - corner && (p.y < oy + corner || p.y > oy + oh - corner) {
        edges |= ResizeEdge::RIGHT;
    }
    if p.y < oy + near || p.y < oy + corner && (p.x < ox + corner || p.x > ox + ow - corner) {
        edges |= ResizeEdge::TOP;
    }
    if p.y >= oy + oh - near || p.y >= oy + oh - corner && (p.x < ox + corner || p.x > ox + ow - corner) {
        edges |= ResizeEdge::BOTTOM;
    }
    if edges.is_empty() {
        Some(Hit::Title)
    } else {
        Some(Hit::Edge(edges))
    }
}

impl Olwm {
    /// Janela (de cima para baixo) e o que há nela no ponto `p`.
    pub fn frame_at(&self, p: Point<f64, Logical>) -> Option<(Window, Hit)> {
        let theme = &self.config.theme;
        for w in self.space.elements().rev() {
            let Some(loc) = self.space.element_location(w) else {
                continue;
            };
            let size = w.geometry().size;
            let (t, b) = deco_sizes(w, theme);
            let resizable = t > 0 && !is_maximized(w);
            if let Some(hit) = hit_test(
                p,
                Rectangle::new(loc, size),
                t,
                b,
                theme.resize_margin,
                resizable,
                theme,
            ) {
                return Some((w.clone(), hit));
            }
            // Popups e partes fora da geometria (sombras de apps com bordas próprias).
            if w.is_in_input_region(&(p - loc.to_f64() + w.geometry().loc.to_f64())) {
                return Some((w.clone(), Hit::Content));
            }
        }
        None
    }

    /// Elementos da moldura (barra de título e bordas) de uma janela, para desenhar
    /// logo acima do conteúdo dela.
    pub fn frame_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        w: &Window,
        scale: f64,
        out: &mut Vec<OlwmElement>,
    ) {
        let theme = self.config.theme.clone();
        let (t, b) = deco_sizes(w, &theme);
        if t == 0 {
            return;
        }
        let Some(loc) = self.space.element_location(w) else {
            return;
        };
        let size = w.geometry().size;
        let active = self.focused_window().as_ref() == Some(w);
        let key = DecoKey {
            width: size.w,
            scale,
            title: title_of(w),
            active,
            maximized: is_maximized(w),
            hover: self.hover.as_ref().filter(|(hw, _)| hw == w).map(|(_, b)| *b),
            pressed: self.pressed.as_ref().filter(|(pw, _)| pw == w).map(|(_, b)| *b),
            generation: self.theme_generation,
        };
        let text = &mut self.text;
        let c = &theme.colors;
        let border_color = if active {
            c.border_active
        } else {
            c.border_inactive
        };
        with_data(w, |data| {
            let fresh = data.deco.as_ref().is_none_or(|d| d.key != key);
            if fresh {
                let st = TitleState {
                    title: &key.title,
                    active: key.active,
                    maximized: key.maximized,
                    hover: key.hover,
                    pressed: key.pressed,
                };
                let pm = deco::render_titlebar(text, &theme, size.w.max(1), scale, &st);
                let title = MemoryRenderBuffer::from_slice(
                    pm.data(),
                    Fourcc::Abgr8888,
                    (pm.width() as i32, pm.height() as i32),
                    1,
                    Transform::Normal,
                    None,
                );
                let borders = match data.deco.take() {
                    Some(d) => d.borders,
                    None => std::array::from_fn(|_| SolidColorBuffer::default()),
                };
                data.deco = Some(DecoCache {
                    key: key.clone(),
                    title,
                    title_px: (pm.width() as i32, pm.height() as i32),
                    borders,
                });
            }
            let cache = data.deco.as_mut().expect("moldura acabou de ser criada");
            let outer = outer_rect(loc, size, t, b);
            let color = border_color.to_f32();
            // Cima, baixo, esquerda, direita.
            let rects = [
                Rectangle::new(outer.loc, (outer.size.w, b).into()),
                Rectangle::new(
                    (outer.loc.x, outer.loc.y + outer.size.h - b).into(),
                    (outer.size.w, b).into(),
                ),
                Rectangle::new(
                    (outer.loc.x, outer.loc.y + b).into(),
                    (b, outer.size.h - 2 * b).into(),
                ),
                Rectangle::new(
                    (outer.loc.x + outer.size.w - b, outer.loc.y + b).into(),
                    (b, outer.size.h - 2 * b).into(),
                ),
            ];
            if b > 0 {
                for (buf, r) in cache.borders.iter_mut().zip(rects) {
                    buf.update(r.size, color);
                    let pos = r.loc.to_physical_precise_round(Scale::from(scale));
                    out.push(
                        SolidColorRenderElement::from_buffer(buf, pos, scale, 1.0, Kind::Unspecified).into(),
                    );
                }
            }
            let title_loc = Point::<i32, Logical>::from((loc.x, loc.y - t))
                .to_f64()
                .to_physical(scale);
            match MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                title_loc,
                &cache.title,
                None,
                // Recorte = o buffer inteiro, em pixels (com só o `size`, o Smithay
                // recortaria pelo tamanho lógico e cortaria a barra em escala > 1).
                Some(Rectangle::from_size(
                    (cache.title_px.0 as f64, cache.title_px.1 as f64).into(),
                )),
                Some((size.w, t).into()),
                Kind::Unspecified,
            ) {
                Ok(e) => out.push(e.into()),
                Err(e) => tracing::warn!("title bar upload failed: {e:?}"),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point<f64, Logical> {
        Point::from((x, y))
    }

    #[test]
    fn hits() {
        let theme = Theme::default();
        // Conteúdo em (100, 100) 400×300; barra 30, borda 1, faixa 6.
        let r = Rectangle::new((100, 100).into(), (400, 300).into());
        let h = |x, y| hit_test(p(x, y), r, 30, 1, 6, true, &theme);
        assert_eq!(h(200.0, 200.0), Some(Hit::Content));
        assert_eq!(h(200.0, 85.0), Some(Hit::Title));
        assert_eq!(h(495.0, 85.0), Some(Hit::Button(Button::Close)));
        assert_eq!(h(420.0, 85.0), Some(Hit::Button(Button::Maximize)));
        assert_eq!(h(380.0, 85.0), Some(Hit::Button(Button::Minimize)));
        // Bordas e cantos (fora do conteúdo, dentro da faixa).
        assert_eq!(h(96.0, 200.0), Some(Hit::Edge(ResizeEdge::LEFT)));
        assert_eq!(h(504.0, 200.0), Some(Hit::Edge(ResizeEdge::RIGHT)));
        assert_eq!(h(300.0, 404.0), Some(Hit::Edge(ResizeEdge::BOTTOM)));
        assert_eq!(h(300.0, 66.0), Some(Hit::Edge(ResizeEdge::TOP)));
        assert_eq!(h(96.0, 404.0), Some(Hit::Edge(ResizeEdge::BOTTOM_LEFT)));
        assert_eq!(h(504.0, 66.0), Some(Hit::Edge(ResizeEdge::TOP_RIGHT)));
        // Longe: nada.
        assert_eq!(h(50.0, 50.0), None);
        assert_eq!(h(300.0, 420.0), None);
    }

    #[test]
    fn maximized_has_no_edges() {
        let theme = Theme::default();
        let r = Rectangle::new((0, 30).into(), (800, 570).into());
        let h = |x, y| hit_test(p(x, y), r, 30, 0, 6, false, &theme);
        assert_eq!(h(400.0, 1.0), Some(Hit::Title));
        assert_eq!(h(799.0, 1.0), Some(Hit::Button(Button::Close)));
        assert_eq!(h(400.0, 300.0), Some(Hit::Content));
        assert_eq!(h(400.0, 601.0), None);
    }

    #[test]
    fn outer() {
        let o = outer_rect((100, 100).into(), (400, 300).into(), 30, 1);
        assert_eq!(o, Rectangle::new((99, 69).into(), (402, 332).into()));
    }
}
