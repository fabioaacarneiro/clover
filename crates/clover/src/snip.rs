//! O recorte de tela (Win+Shift+S), desenhado pelo compositor (D28).
//!
//! Ao abrir, a tela congela (`frozen.rs`) e aparece escurecida, com a barra dos modos
//! no alto do monitor principal. A área escolhida aparece nas cores normais:
//! - retângulo: arrastar com o botão esquerdo (soltar termina);
//! - janela: a janela sob o mouse (um clique escolhe);
//! - tela inteira: o monitor sob o mouse (um clique escolhe).
//!
//! O recorte vai para a área de transferência e vira um aviso na Central de Ações;
//! clicar no aviso grava o arquivo e abre a imagem. Esc ou o X cancelam.
//!
//! As contas (arraste, o que está sob o mouse, o pedaço na imagem) são funções puras
//! no começo do arquivo, com testes.

use std::path::PathBuf;

use clover_draw::draw_list::DrawList;
use clover_draw::snip::{BUTTON, SnipButton, button_at, toolbar_position, toolbar_width};
use smithay::{
    backend::input::ButtonState,
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Physical, Point, Rectangle},
};

use crate::frozen::FrozenScreen;
use crate::render::CloverElement;
use crate::screencopy_logic::crop_rgba;
use crate::screenshot::{OutputImage, compose_outputs, encode_png};
use crate::state::Clover;

/// O botão esquerdo do mouse (código do Linux).
const BTN_LEFT: u32 = 0x110;
/// Um arraste menor que isto (em pontos) é um clique: não recorta.
const MIN_DRAG: i32 = 2;

/// O retângulo do arraste de `a` até `b`, em qualquer direção. `None`: arraste
/// pequeno demais (foi só um clique).
pub fn drag_rect(a: Point<f64, Logical>, b: Point<f64, Logical>) -> Option<Rectangle<i32, Logical>> {
    let left = a.x.min(b.x).round() as i32;
    let top = a.y.min(b.y).round() as i32;
    let right = a.x.max(b.x).round() as i32;
    let bottom = a.y.max(b.y).round() as i32;
    let too_small = right - left < MIN_DRAG || bottom - top < MIN_DRAG;
    if too_small {
        return None;
    }
    Some(Rectangle::new(
        (left, top).into(),
        (right - left, bottom - top).into(),
    ))
}

/// O primeiro retângulo da lista que contém `p` (a lista vem da frente para trás).
pub fn rect_at(rects: &[Rectangle<i32, Logical>], p: Point<f64, Logical>) -> Option<Rectangle<i32, Logical>> {
    for rect in rects {
        if rect.to_f64().contains(p) {
            return Some(*rect);
        }
    }
    None
}

/// O pedaço `area` (lógico, na área de trabalho) na imagem que junta os monitores
/// (`compose_outputs`): mesma conta de lá, posição lógica vezes a maior escala.
/// `outputs`: a posição lógica e a escala de cada monitor.
pub fn composite_region(
    area: Rectangle<i32, Logical>,
    outputs: &[(Rectangle<i32, Logical>, f64)],
) -> Rectangle<i32, Physical> {
    let mut max_scale: f64 = 1.0;
    let (mut min_x, mut min_y) = (i32::MAX, i32::MAX);
    for (geometry, scale) in outputs {
        max_scale = max_scale.max(*scale);
        min_x = min_x.min(geometry.loc.x);
        min_y = min_y.min(geometry.loc.y);
    }
    let edge = |v: i32, min: i32| ((v - min) as f64 * max_scale).round() as i32;
    let left = edge(area.loc.x, min_x);
    let top = edge(area.loc.y, min_y);
    let right = edge(area.loc.x + area.size.w, min_x);
    let bottom = edge(area.loc.y + area.size.h, min_y);
    Rectangle::new((left, top).into(), (right - left, bottom - top).into())
}

/// O recorte aberto.
pub struct Snip {
    frozen: FrozenScreen,
    /// O modo: `Rect`, `Window` ou `Fullscreen` (nunca `Close`).
    mode: SnipButton,
    /// Onde o arraste começou (modo retângulo, botão apertado).
    drag_from: Option<Point<f64, Logical>>,
    /// As janelas (com a moldura) no instante do congelar, da frente para trás.
    windows: Vec<Rectangle<i32, Logical>>,
    /// Onde fica a barra.
    toolbar: Rectangle<i32, Logical>,
    hover: Option<SnipButton>,
    drawn: Option<(String, DrawList)>,
}

impl Clover {
    /// Abre o recorte com a tela congelada (chamado pelo `capture.rs`, que tem as
    /// imagens).
    pub fn open_snip(&mut self, frozen: FrozenScreen) {
        let mut windows = Vec::new();
        let in_front_first: Vec<_> = self.space.elements().rev().cloned().collect();
        for window in in_front_first {
            if let Some(rect) = self.window_frame_rect(&window) {
                windows.push(rect);
            }
        }
        let main = frozen.outputs.first().map(|o| o.geometry).unwrap_or_default();
        let (x, y) = toolbar_position(main.loc.x, main.loc.y, main.size.w);
        let toolbar = Rectangle::new((x, y).into(), (toolbar_width(), BUTTON).into());
        self.snip = Some(Snip {
            frozen,
            mode: SnipButton::Rect,
            drag_from: None,
            windows,
            toolbar,
            hover: None,
            drawn: None,
        });
        self.dirty = true;
    }

    /// Fecha sem recortar.
    pub fn close_snip(&mut self) {
        self.snip = None;
        self.dirty = true;
    }

    /// Uma tecla com o recorte aberto: Esc cancela; as outras não fazem nada (e não
    /// chegam aos apps).
    pub fn snip_key(&mut self, is_escape: bool) {
        if is_escape {
            self.close_snip();
        }
    }

    pub fn snip_motion(&mut self, pos: Point<f64, Logical>) {
        let Some(snip) = self.snip.as_mut() else { return };
        snip.hover = toolbar_button(snip, pos);
        self.dirty = true;
    }

    /// Um botão do mouse com o recorte aberto.
    pub fn snip_button(&mut self, button: u32, state: ButtonState) {
        let pos = self.pointer_location;
        // O soltar de um clique engolido aqui também não vai para o app.
        if state == ButtonState::Released && self.swallowed_button == Some(button) {
            self.swallowed_button = None;
        }
        if button != BTN_LEFT {
            return;
        }
        let Some(snip) = self.snip.as_mut() else { return };
        if state == ButtonState::Released {
            let Some(from) = snip.drag_from.take() else { return };
            if let Some(area) = drag_rect(from, pos) {
                self.finish_snip(area);
            }
            return;
        }
        self.swallowed_button = Some(button);
        if let Some(clicked) = toolbar_button(snip, pos) {
            match clicked {
                SnipButton::Close => self.close_snip(),
                mode => {
                    snip.mode = mode;
                    self.dirty = true;
                }
            }
            return;
        }
        match snip.mode {
            SnipButton::Rect => snip.drag_from = Some(pos),
            _ => {
                if let Some(area) = chosen_area(snip, pos) {
                    self.finish_snip(area);
                }
            }
        }
    }

    /// Recorta `area` da tela congelada: área de transferência e aviso.
    fn finish_snip(&mut self, area: Rectangle<i32, Logical>) {
        let Some(snip) = self.snip.take() else { return };
        self.dirty = true;
        match snip_png(&snip.frozen, area) {
            Ok(png) => {
                self.copy_png_to_clipboard(png.clone());
                self.snip_notification(png);
            }
            Err(e) => tracing::warn!("snip failed: {e}"),
        }
    }

    /// O aviso "Snip copied to clipboard", com a miniatura (o próprio recorte, gravado
    /// num arquivo temporário: o aviso mostra ícones a partir de arquivos).
    fn snip_notification(&mut self, png: Vec<u8>) {
        let dir = std::env::var_os("XDG_RUNTIME_DIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let path = dir.join(format!(
            "clover-snip-{}.png",
            self.start_time.elapsed().as_millis()
        ));
        if let Err(e) = std::fs::write(&path, png) {
            tracing::warn!("snip: {}: {e}", path.display());
            return;
        }
        self.add_local_notification(
            "Snip copied to clipboard",
            "Select here to save and open the snip.",
            path,
        );
    }

    /// Os elementos do recorte (por cima de tudo): a barra, a área escolhida nas cores
    /// normais e a tela escurecida.
    pub fn snip_elements(&mut self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<CloverElement>) {
        let pos = self.pointer_location;
        let Some(snip) = self.snip.as_mut() else { return };
        let key = format!(
            "{scale}|{:?}|{:?}|{}",
            snip.mode, snip.hover, self.theme_generation
        );
        let fresh = matches!(&snip.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let list = clover_draw::snip::render(&self.config.theme, scale, snip.mode, snip.hover);
            snip.drawn = Some((key, list));
        }
        let list = snip.drawn.as_ref().map(|(_, l)| l.clone());
        let toolbar_loc = snip.toolbar.loc;
        let highlight = current_area(snip, pos);
        if let Some(list) = list {
            self.piece_elements(renderer, "snip-toolbar", &list, toolbar_loc, scale, out);
        }
        let Some(snip) = self.snip.as_ref() else { return };
        if let Some(area) = highlight {
            snip.frozen.normal_elements(renderer, area, scale, out);
        }
        snip.frozen.dark_elements(renderer, scale, out);
    }
}

/// O botão da barra sob `pos`.
fn toolbar_button(snip: &Snip, pos: Point<f64, Logical>) -> Option<SnipButton> {
    if !snip.toolbar.to_f64().contains(pos) {
        return None;
    }
    let x = (pos.x - snip.toolbar.loc.x as f64) as i32;
    let y = (pos.y - snip.toolbar.loc.y as f64) as i32;
    button_at(x, y)
}

/// A área que um clique em `pos` escolhe nos modos janela e tela inteira.
fn chosen_area(snip: &Snip, pos: Point<f64, Logical>) -> Option<Rectangle<i32, Logical>> {
    match snip.mode {
        SnipButton::Window => rect_at(&snip.windows, pos),
        SnipButton::Fullscreen => {
            let screens: Vec<_> = snip.frozen.outputs.iter().map(|o| o.geometry).collect();
            rect_at(&screens, pos)
        }
        _ => None,
    }
}

/// A área que aparece nas cores normais agora (o arraste, ou o que está sob o mouse).
fn current_area(snip: &Snip, pos: Point<f64, Logical>) -> Option<Rectangle<i32, Logical>> {
    if toolbar_button(snip, pos).is_some() {
        return None;
    }
    match snip.mode {
        SnipButton::Rect => drag_rect(snip.drag_from?, pos),
        _ => chosen_area(snip, pos),
    }
}

/// O PNG do pedaço `area` da tela congelada.
fn snip_png(frozen: &FrozenScreen, area: Rectangle<i32, Logical>) -> Result<Vec<u8>, String> {
    let images: Vec<&OutputImage> = frozen.outputs.iter().map(|o| &o.image).collect();
    let (rgba, width, height) = compose_outputs(&images);
    let places: Vec<_> = frozen
        .outputs
        .iter()
        .map(|o| (o.geometry, o.image.scale))
        .collect();
    let whole = Rectangle::from_size((width, height).into());
    let region = composite_region(area, &places)
        .intersection(whole)
        .ok_or("the snip is outside the screen")?;
    let piece = crop_rgba(&rgba, width, region);
    encode_png(piece, region.size.w, region.size.h)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Logical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn arraste_em_qualquer_direcao() {
        let a = Point::from((300.0, 250.0));
        let b = Point::from((100.0, 100.0));
        assert_eq!(drag_rect(a, b), Some(rect(100, 100, 200, 150)));
        assert_eq!(drag_rect(b, a), Some(rect(100, 100, 200, 150)));
    }

    #[test]
    fn clique_sem_arraste_nao_recorta() {
        let a = Point::from((100.0, 100.0));
        assert_eq!(drag_rect(a, a), None);
        assert_eq!(drag_rect(a, Point::from((101.0, 150.0))), None);
    }

    #[test]
    fn janela_da_frente_primeiro() {
        let windows = [rect(100, 100, 200, 200), rect(0, 0, 500, 500)];
        assert_eq!(rect_at(&windows, Point::from((150.0, 150.0))), Some(windows[0]));
        assert_eq!(rect_at(&windows, Point::from((400.0, 400.0))), Some(windows[1]));
        assert_eq!(rect_at(&windows, Point::from((600.0, 10.0))), None);
    }

    #[test]
    fn pedaco_na_imagem_dos_monitores() {
        // Um monitor em escala 1: igual.
        let one = [(rect(0, 0, 1280, 800), 1.0)];
        assert_eq!(
            composite_region(rect(100, 100, 200, 150), &one),
            Rectangle::new((100, 100).into(), (200, 150).into())
        );
        // Dois monitores, o segundo começa em 1536 (lógico) e a maior escala é 1,25.
        let two = [(rect(0, 0, 1536, 864), 1.25), (rect(1536, 0, 1920, 1080), 1.0)];
        assert_eq!(
            composite_region(rect(1536, 0, 100, 100), &two),
            Rectangle::new((1920, 0).into(), (125, 125).into())
        );
    }
}
