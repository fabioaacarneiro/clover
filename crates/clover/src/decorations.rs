//! Moldura das janelas no modo float: a barra de título do Windows 10 desenhada pelo
//! clover, a borda de 1 px e a faixa invisível onde dá para redimensionar.
//!
//! O `Space` guarda a posição do **conteúdo** (a área do app). A barra de título fica
//! logo acima dele e a borda em volta dos dois:
//!
//! ```text
//!   ┌──────────────────────────────┐  ← borda (border)
//!   │ Título              _  □  X  │  ← barra de título (title)
//!   ├──────────────────────────────┤
//!   │                              │
//!   │          conteúdo            │
//!   │                              │
//!   └──────────────────────────────┘
//!   + uma faixa invisível de `margin` pontos em volta, para pegar e redimensionar
//! ```

use clover_config::Theme;
use clover_draw::deco::{self, Button, TitleState};
use clover_draw::text::Text;
use smithay::{
    backend::renderer::{
        element::{
            Kind,
            solid::{SolidColorBuffer, SolidColorRenderElement},
        },
        gles::GlesRenderer,
    },
    desktop::{Window, WindowSurfaceType, space::SpaceElement},
    reexports::wayland_protocols::xdg::shell::server::xdg_toplevel,
    utils::{Logical, Physical, Point, Rectangle, Scale},
};

use crate::render::CloverElement;
use crate::state::Clover;
use crate::window_data::{
    has_server_titlebar, is_fullscreen, is_maximized, surface_origin, title_of, with_data,
};

/// Quantos pontos, a partir do topo da moldura, redimensionam em vez de mover.
const TOP_RESIZE_STRIP: f64 = 4.0;
/// Perto de um canto (até esta distância) puxa os dois lados ao mesmo tempo.
const CORNER_GRAB: f64 = 16.0;

bitflags::bitflags! {
    /// Lados sendo puxados ao redimensionar (mesmos valores do `xdg_toplevel`).
    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    pub struct ResizeEdge: u32 {
        const TOP = 0b0001;
        const BOTTOM = 0b0010;
        const LEFT = 0b0100;
        const RIGHT = 0b1000;
        const TOP_LEFT = Self::TOP.bits() | Self::LEFT.bits();
        const BOTTOM_LEFT = Self::BOTTOM.bits() | Self::LEFT.bits();
        const TOP_RIGHT = Self::TOP.bits() | Self::RIGHT.bits();
        const BOTTOM_RIGHT = Self::BOTTOM.bits() | Self::RIGHT.bits();
    }
}

impl From<xdg_toplevel::ResizeEdge> for ResizeEdge {
    fn from(x: xdg_toplevel::ResizeEdge) -> Self {
        Self::from_bits_truncate(x as u32)
    }
}

/// Medidas da moldura de uma janela.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameSizes {
    /// Altura da barra de título (0 = sem barra: o app desenha a dele).
    pub title: i32,
    /// Espessura da borda visível.
    pub border: i32,
    /// Faixa invisível em volta da borda para redimensionar (0 = não redimensiona).
    pub margin: i32,
}

/// As medidas da moldura desta janela agora.
pub fn frame_sizes(w: &Window, theme: &Theme) -> FrameSizes {
    if !has_server_titlebar(w) || is_fullscreen(w) {
        return FrameSizes::default();
    }
    if is_maximized(w) {
        // Maximizada: só a barra, sem borda e sem redimensionar (como no Windows).
        return FrameSizes {
            title: theme.title_height,
            border: 0,
            margin: 0,
        };
    }
    FrameSizes {
        title: theme.title_height,
        border: theme.border_width,
        margin: theme.resize_margin,
    }
}

/// Retângulo de fora da moldura (borda + barra + conteúdo).
pub fn outer_rect(content: Rectangle<i32, Logical>, s: FrameSizes) -> Rectangle<i32, Logical> {
    let b = s.border;
    Rectangle::new(
        (content.loc.x - b, content.loc.y - s.title - b).into(),
        (content.size.w + 2 * b, content.size.h + s.title + 2 * b).into(),
    )
}

/// As quatro faixas da borda: cima, baixo, esquerda, direita.
pub fn border_rects(outer: Rectangle<i32, Logical>, b: i32) -> [Rectangle<i32, Logical>; 4] {
    let (x, y, w, h) = (outer.loc.x, outer.loc.y, outer.size.w, outer.size.h);
    [
        Rectangle::new((x, y).into(), (w, b).into()),
        Rectangle::new((x, y + h - b).into(), (w, b).into()),
        Rectangle::new((x, y + b).into(), (b, h - 2 * b).into()),
        Rectangle::new((x + w - b, y + b).into(), (b, h - 2 * b).into()),
    ]
}

/// O retângulo em pixels da tela, arredondando cada borda (e não a posição e o
/// tamanho separados). Assim duas peças que se encostam em pontos se encostam também
/// em pixels, sem fresta: em 125%, a borda de 149 a 150 pontos vai de 186 a 188 pixels
/// e o app, que começa em 150 pontos, em 188.
pub fn physical_rect(rect: Rectangle<i32, Logical>, scale: f64) -> Rectangle<i32, Physical> {
    let edge = |points: i32| (points as f64 * scale).round() as i32;
    let (left, top) = (edge(rect.loc.x), edge(rect.loc.y));
    let (right, bottom) = (edge(rect.loc.x + rect.size.w), edge(rect.loc.y + rect.size.h));
    Rectangle::new((left, top).into(), (right - left, bottom - top).into())
}

/// Uma faixa de cor sólida (borda) em `rect`, sem fresta em escala fracionária. O
/// `buffer` guarda o tamanho já em pixels da tela (por isso a escala 1 abaixo).
pub fn solid_strip(
    buffer: &mut SolidColorBuffer,
    rect: Rectangle<i32, Logical>,
    scale: f64,
    color: [f32; 4],
) -> SolidColorRenderElement {
    let pixels = physical_rect(rect, scale);
    buffer.update((pixels.size.w, pixels.size.h), color);
    SolidColorRenderElement::from_buffer(buffer, pixels.loc, 1.0, 1.0, Kind::Unspecified)
}

/// O que há sob o mouse numa janela.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// A área do app (o clique vai para ele).
    Content,
    /// A barra de título, fora dos botões (arrasta a janela).
    Title,
    Button(Button),
    /// Borda ou faixa invisível (redimensiona por esses lados).
    Edge(ResizeEdge),
}

/// O que há no ponto `p` numa janela com o conteúdo em `content`. `None` = fora dela.
pub fn hit_test(
    p: Point<f64, Logical>,
    content: Rectangle<i32, Logical>,
    s: FrameSizes,
    theme: &Theme,
) -> Option<Hit> {
    if content.to_f64().contains(p) {
        return Some(Hit::Content);
    }
    let outer = outer_rect(content, s);
    let grab_zone = Rectangle::new(
        (outer.loc.x - s.margin, outer.loc.y - s.margin).into(),
        (outer.size.w + 2 * s.margin, outer.size.h + 2 * s.margin).into(),
    );
    if !grab_zone.to_f64().contains(p) {
        return None;
    }

    // Distâncias até cada lado de fora da moldura (negativas = na faixa invisível).
    let from_left = p.x - outer.loc.x as f64;
    let from_right = (outer.loc.x + outer.size.w) as f64 - p.x;
    let from_top = p.y - outer.loc.y as f64;
    let from_bottom = (outer.loc.y + outer.size.h) as f64 - p.y;

    let resizable = s.margin > 0;
    let title = Rectangle::new(
        (content.loc.x, content.loc.y - s.title).into(),
        (content.size.w, s.title).into(),
    );
    let in_top_strip = resizable && from_top < TOP_RESIZE_STRIP;
    if title.to_f64().contains(p) && !in_top_strip {
        let x = p.x - title.loc.x as f64;
        let y = p.y - title.loc.y as f64;
        return Some(match deco::hit(content.size.w, x, y, theme) {
            Some(button) => Hit::Button(button),
            None => Hit::Title,
        });
    }
    if !resizable {
        return Some(Hit::Title);
    }

    let side = s.border.max(1) as f64;
    let mut on_left = from_left < side;
    let mut on_right = from_right <= side;
    let mut on_top = from_top < TOP_RESIZE_STRIP;
    let mut on_bottom = from_bottom <= side;
    // Perto de um canto, puxa os dois lados.
    let on_vertical_side = on_left || on_right;
    let on_horizontal_side = on_top || on_bottom;
    if on_vertical_side {
        on_top |= from_top < CORNER_GRAB;
        on_bottom |= from_bottom < CORNER_GRAB;
    }
    if on_horizontal_side {
        on_left |= from_left < CORNER_GRAB;
        on_right |= from_right < CORNER_GRAB;
    }

    let mut edges = ResizeEdge::empty();
    edges.set(ResizeEdge::LEFT, on_left);
    edges.set(ResizeEdge::RIGHT, on_right);
    edges.set(ResizeEdge::TOP, on_top);
    edges.set(ResizeEdge::BOTTOM, on_bottom);
    if edges.is_empty() {
        Some(Hit::Title)
    } else {
        Some(Hit::Edge(edges))
    }
}

/// Barra de título já descrita (a lista de desenho) e as bordas. Refeita só quando
/// algo muda (a chave); a placa de vídeo desenha (ver `list_render.rs`).
pub struct DecoCache {
    key: DecoKey,
    title: clover_draw::draw_list::DrawList,
    borders: [SolidColorBuffer; 4],
}

/// Tudo o que muda a aparência da barra.
#[derive(Clone, Debug, PartialEq)]
struct DecoKey {
    width: i32,
    scale: f64,
    title: String,
    active: bool,
    maximized: bool,
    hover: Option<Button>,
    pressed: Option<Button>,
    theme_generation: u64,
}

/// Descreve a barra de título (lista de desenho, em pixels da tela).
fn draw_title(text: &mut Text, theme: &Theme, key: &DecoKey) -> clover_draw::draw_list::DrawList {
    let st = TitleState {
        title: &key.title,
        active: key.active,
        maximized: key.maximized,
        hover: key.hover,
        pressed: key.pressed,
    };
    deco::render_titlebar(text, theme, key.width.max(1), key.scale, &st)
}

impl Clover {
    /// Janela (de cima para baixo) e o que há nela no ponto `p`.
    pub fn frame_at(&self, p: Point<f64, Logical>) -> Option<(Window, Hit)> {
        // De cima para baixo: as janelas com a moldura do Windows (todas no float; as
        // flutuantes no tiling) e, no tiling, depois as lado a lado.
        for w in self.space.elements().rev() {
            if !self.uses_float_frame(w) && !is_fullscreen(w) {
                continue;
            }
            if let Some(hit) = self.float_hit(w, p) {
                return Some((w.clone(), hit));
            }
        }
        if self.mode == clover_config::WmMode::Tiling {
            return self.tiling_frame_at(p);
        }
        None
    }

    /// O que há em `p` numa janela com a moldura do Windows (ou `None`).
    fn float_hit(&self, w: &Window, p: Point<f64, Logical>) -> Option<Hit> {
        let theme = &self.config.theme;
        let loc = self.space.element_location(w)?;
        let origin = surface_origin(w, loc).to_f64();
        // Menus do app primeiro: podem passar por cima da barra e da borda.
        if w.surface_under(p - origin, WindowSurfaceType::POPUP).is_some() {
            return Some(Hit::Content);
        }
        let content = Rectangle::new(loc, w.geometry().size);
        if let Some(hit) = hit_test(p, content, frame_sizes(w, theme), theme) {
            return Some(hit);
        }
        // Fora da geometria, mas dentro do app (sombras e bordas que ele desenha).
        if w.is_in_input_region(&(p - origin)) {
            return Some(Hit::Content);
        }
        None
    }

    /// O retângulo da janela com a moldura (barra de título e bordas), na área de
    /// trabalho. Sem a moldura do clover (tiling), só o conteúdo.
    pub fn window_frame_rect(&self, w: &Window) -> Option<Rectangle<i32, Logical>> {
        let loc = self.space.element_location(w)?;
        let content = Rectangle::new(loc, w.geometry().size);
        if !self.uses_float_frame(w) {
            return Some(content);
        }
        Some(outer_rect(content, frame_sizes(w, &self.config.theme)))
    }

    /// Elementos da moldura de uma janela (barra de título e bordas).
    pub fn decoration_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        w: &Window,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let sizes = frame_sizes(w, &self.config.theme);
        if sizes.title == 0 {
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
            theme_generation: self.theme_generation,
        };
        let colors = &self.config.theme.colors;
        let border_color = if active {
            colors.border_active
        } else {
            colors.border_inactive
        };
        let outer = outer_rect(Rectangle::new(loc, size), sizes);
        let title_loc = Point::<i32, Logical>::from((loc.x, loc.y - sizes.title));

        // Separa os campos para usar o texto (mutável) e o tema ao mesmo tempo.
        let Clover {
            text,
            config,
            list_cache,
            ..
        } = self;
        let piece = format!("title {:?}", with_data(w, |d| d.id));
        with_data(w, |data| {
            let stale = match &data.deco {
                Some(cache) => cache.key != key,
                None => true,
            };
            if stale {
                let title = draw_title(text, &config.theme, &key);
                let borders = match data.deco.take() {
                    Some(old) => old.borders,
                    None => std::array::from_fn(|_| SolidColorBuffer::default()),
                };
                data.deco = Some(DecoCache {
                    key: key.clone(),
                    title,
                    borders,
                });
            }
            let Some(cache) = data.deco.as_mut() else { return };

            if sizes.border > 0 {
                let rects = border_rects(outer, sizes.border);
                for (buffer, rect) in cache.borders.iter_mut().zip(rects) {
                    out.push(solid_strip(buffer, rect, scale, border_color.to_f32()).into());
                }
            }
            let origin = title_loc.to_physical_precise_round(Scale::from(scale));
            list_cache.elements(renderer, text, &piece, &cache.title, origin, out);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f64, y: f64) -> Point<f64, Logical> {
        Point::from((x, y))
    }

    const NORMAL: FrameSizes = FrameSizes {
        title: 30,
        border: 1,
        margin: 6,
    };

    #[test]
    fn hits() {
        let theme = Theme::default();
        // Conteúdo em (100, 100) 400×300; moldura de fora em (99, 69) 402×332.
        let r = Rectangle::new((100, 100).into(), (400, 300).into());
        let h = |x, y| hit_test(p(x, y), r, NORMAL, &theme);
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
    fn top_strip_is_one_limit() {
        let theme = Theme::default();
        let r = Rectangle::new((100, 100).into(), (400, 300).into());
        // Moldura começa em y=69: até 72.x redimensiona; de 73 em diante é o botão.
        assert_eq!(
            hit_test(p(495.0, 72.5), r, NORMAL, &theme),
            Some(Hit::Edge(ResizeEdge::TOP_RIGHT))
        );
        assert_eq!(
            hit_test(p(495.0, 73.0), r, NORMAL, &theme),
            Some(Hit::Button(Button::Close))
        );
        assert_eq!(hit_test(p(300.0, 73.0), r, NORMAL, &theme), Some(Hit::Title));
    }

    #[test]
    fn maximized_has_no_edges() {
        let theme = Theme::default();
        let r = Rectangle::new((0, 30).into(), (800, 570).into());
        let s = FrameSizes {
            title: 30,
            border: 0,
            margin: 0,
        };
        let h = |x, y| hit_test(p(x, y), r, s, &theme);
        assert_eq!(h(400.0, 1.0), Some(Hit::Title));
        assert_eq!(h(799.0, 1.0), Some(Hit::Button(Button::Close)));
        assert_eq!(h(400.0, 300.0), Some(Hit::Content));
        assert_eq!(h(400.0, 601.0), None);
    }

    #[test]
    fn outer_and_borders() {
        let o = outer_rect(Rectangle::new((100, 100).into(), (400, 300).into()), NORMAL);
        assert_eq!(o, Rectangle::new((99, 69).into(), (402, 332).into()));
        let [top, bottom, left, right] = border_rects(o, 1);
        assert_eq!(top, Rectangle::new((99, 69).into(), (402, 1).into()));
        assert_eq!(bottom, Rectangle::new((99, 400).into(), (402, 1).into()));
        assert_eq!(left, Rectangle::new((99, 70).into(), (1, 330).into()));
        assert_eq!(right, Rectangle::new((500, 70).into(), (1, 330).into()));
    }

    #[test]
    fn borda_sem_fresta_em_125() {
        // Borda de 1 ponto à esquerda do app que começa em x = 150.
        let left = Rectangle::new((149, 0).into(), (1, 10).into());
        let pixels = physical_rect(left, 1.25);
        assert_eq!((pixels.loc.x, pixels.size.w), (186, 2));
        // Termina onde o app começa (150 × 1,25 = 187,5 → 188).
        assert_eq!(pixels.loc.x + pixels.size.w, 188);
        // Em 100% nada muda.
        let same = physical_rect(left, 1.0);
        assert_eq!((same.loc.x, same.size.w, same.size.h), (149, 1, 10));
    }
}
