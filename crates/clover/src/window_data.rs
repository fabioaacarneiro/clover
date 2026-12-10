//! O que o clover guarda em cada janela, e perguntas simples sobre ela
//! (está maximizada? qual o título? tem a barra do servidor?).
//!
//! Sobre o estado das janelas no xdg-shell: o clover muda o estado **pendente**
//! (`with_pending_state`) e manda um *configure* ao app. Quando o app confirma
//! (*ack*), aquilo vira o estado **atual** (`current_state`). Para decidir o que fazer
//! agora (ex.: "maximizar ou restaurar?") olhamos o pendente, que é o mais recente.

use std::cell::RefCell;

use smithay::{
    desktop::Window,
    reexports::wayland_protocols::xdg::{
        decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as DecorationMode,
        shell::server::xdg_toplevel,
    },
    utils::{Logical, Point, Rectangle},
    wayland::{compositor::with_states, shell::xdg::XdgToplevelSurfaceData},
};

use smithay::backend::renderer::element::solid::SolidColorBuffer;

use crate::decorations::{DecoCache, ResizeEdge};

/// Estado do clover em cada janela.
#[derive(Default)]
pub struct WinData {
    /// Número da janela (usado na árvore do tiling).
    pub id: u64,
    /// Workspace onde a janela está (1 a 10).
    pub workspace: u32,
    /// Posição e tamanho no modo float (guardados ao entrar no tiling).
    pub float_rect: Option<Rectangle<i32, Logical>>,
    /// Onde estava ao sair da tela por troca de workspace (modo float).
    pub parked_at: Option<Point<i32, Logical>>,
    /// Bordas da janela no modo tiling (cima, baixo, esquerda, direita).
    pub tile_borders: [SolidColorBuffer; 4],
    /// Já recebeu a posição inicial (no primeiro quadro com tamanho).
    pub placed: bool,
    /// Maximizada: posição e tamanho do conteúdo para restaurar.
    pub restore: Option<Rectangle<i32, Logical>>,
    /// No modo tiling: a janela flutua (fora da árvore), com a moldura do Windows.
    pub floating: bool,
    /// Em tela cheia: posição e tamanho para voltar.
    pub fullscreen_restore: Option<Rectangle<i32, Logical>>,
    /// Encaixada (Aero Snap) nesta zona.
    pub snapped: Option<crate::snap::SnapZone>,
    /// Posição e tamanho antes do encaixe (para voltar).
    pub snap_restore: Option<Rectangle<i32, Logical>>,
    /// Onde estava ao ser minimizada (volta para o mesmo lugar).
    pub minimized_at: Option<Point<i32, Logical>>,
    /// Redimensionando por cima/esquerda: a posição acompanha o novo tamanho.
    pub resize: ResizeState,
    /// Barra de título já desenhada (refeita só quando algo muda).
    pub deco: Option<DecoCache>,
    /// Pediu para vir para a frente sem permissão (`xdg-activation`): o botão do
    /// painel fica laranja até a janela ganhar o foco.
    pub attention: bool,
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

/// Lê ou altera os dados do clover numa janela.
///
/// Exemplo: `with_data(&w, |d| d.placed = true);`
pub fn with_data<T>(w: &Window, f: impl FnOnce(&mut WinData) -> T) -> T {
    let cell = w.user_data().get_or_insert(|| RefCell::new(WinData::default()));
    f(&mut cell.borrow_mut())
}

/// A janela usa a barra de título do clover (o app aceitou o xdg-decoration).
pub fn has_server_titlebar(w: &Window) -> bool {
    let Some(toplevel) = w.toplevel() else {
        return false;
    };
    let pending = toplevel.with_pending_state(|s| s.decoration_mode);
    let current = toplevel.current_state().decoration_mode;
    pending == Some(DecorationMode::ServerSide) || current == Some(DecorationMode::ServerSide)
}

/// Maximizada (pelo estado pendente: o pedido mais recente, mesmo que o app ainda
/// não tenha respondido).
pub fn is_maximized(w: &Window) -> bool {
    let Some(toplevel) = w.toplevel() else {
        return false;
    };
    toplevel.with_pending_state(|s| s.states.contains(xdg_toplevel::State::Maximized))
}

/// Em tela cheia (pelo estado pendente, como em `is_maximized`).
pub fn is_fullscreen(w: &Window) -> bool {
    let Some(toplevel) = w.toplevel() else {
        return false;
    };
    toplevel.with_pending_state(|s| s.states.contains(xdg_toplevel::State::Fullscreen))
}

/// Uma janela de diálogo (tem uma janela "pai" no app): no tiling ela flutua.
pub fn is_dialog(w: &Window) -> bool {
    w.toplevel().is_some_and(|t| t.parent().is_some())
}

pub fn title_of(w: &Window) -> String {
    let Some(toplevel) = w.toplevel() else {
        return String::new();
    };
    with_states(toplevel.wl_surface(), |states| {
        let Some(data) = states.data_map.get::<XdgToplevelSurfaceData>() else {
            return String::new();
        };
        let Ok(data) = data.lock() else {
            return String::new();
        };
        data.title.clone().unwrap_or_default()
    })
}

/// O `app_id` da janela (o nome que o app dá a si mesmo, ex.: `org.kde.konsole`).
pub fn app_id_of(w: &Window) -> String {
    let Some(toplevel) = w.toplevel() else {
        return String::new();
    };
    with_states(toplevel.wl_surface(), |states| {
        let Some(data) = states.data_map.get::<XdgToplevelSurfaceData>() else {
            return String::new();
        };
        let Ok(data) = data.lock() else {
            return String::new();
        };
        data.app_id.clone().unwrap_or_default()
    })
}

/// Onde desenhar a janela, a partir da posição do conteúdo no `Space`.
///
/// Alguns apps desenham sombras ou bordas próprias em volta do conteúdo; a
/// "geometria" da janela diz onde o conteúdo começa dentro da superfície
/// (`geometry().loc`). A superfície começa, então, um pouco antes.
pub fn surface_origin(w: &Window, content_loc: Point<i32, Logical>) -> Point<i32, Logical> {
    content_loc - w.geometry().loc
}
