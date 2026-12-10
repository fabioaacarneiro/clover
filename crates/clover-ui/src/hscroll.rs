//! Área com rolagem para os lados (a lista em colunas do gerenciador de arquivos,
//! que corre de cima para baixo e depois para a direita). A rodinha do mouse rola
//! para os lados, como no Windows; a barra fica embaixo.
//!
//! É a irmã do `scroll_area` (que rola para baixo); as duas são separadas de
//! propósito, para cada uma ficar simples de ler.

use clover_config::Color;

use crate::ui::{Rect, Ui};
use crate::widgets::{scroll_for_pointer, thumb_span};

/// Altura da barra de rolagem e as cores do pegador (as mesmas do `scroll_area`).
const SCROLLBAR_H: f32 = 12.0;
const SCROLL_THUMB: Color = Color::hex(0x4D4D4D);
const SCROLL_THUMB_HOVER: Color = Color::hex(0x7A7A7A);

impl Ui<'_> {
    /// Área com rolagem para os lados no resto da altura. `f` desenha o conteúdo (a
    /// partir do canto da área, com a altura útil em `ui.area_rect().h`) e devolve a
    /// largura total dele.
    pub fn scroll_area_horizontal(&mut self, id_name: &str, f: impl FnOnce(&mut Ui) -> f32) {
        let id = self.next_id(id_name);
        let height = self.area.y + self.area.h - self.cursor.1;
        let rect = self.allocate(0.0, height);
        let hovered = self.pointer().is_some_and(|p| rect.contains(p));

        // A largura do conteúdo vem do quadro anterior (como a altura no `scroll_area`).
        let content = self.mem.content_height.get(&id).copied().unwrap_or(0.0);
        let max_scroll = (content - rect.w).max(0.0);
        let mut scroll = self.mem.scroll.get(&id).copied().unwrap_or(0.0);
        // A rodinha é aplicada depois do conteúdo (abaixo): se houver uma área com
        // rolagem dentro desta e o mouse estiver nela, só ela rola.
        if let Some(wanted) = self.mem.reveal.remove(&id) {
            scroll = crate::widgets::scroll_to_show(scroll, rect.w, wanted.x, wanted.w);
        }
        let scrollable = max_scroll > 0.0;
        let bar = Rect::new(rect.x, rect.y + rect.h - SCROLLBAR_H, rect.w, SCROLLBAR_H);
        let bar_resp = self.interact(id ^ 0x4B5C20, bar);
        if scrollable
            && bar_resp.down_or_clicked()
            && let Some((x, _)) = self.pointer()
        {
            scroll = scroll_for_pointer(x - rect.x, rect.w, content);
        }
        scroll = scroll.clamp(0.0, max_scroll);
        self.mem.scroll.insert(id, scroll);
        let content_h = if scrollable { rect.h - SCROLLBAR_H } else { rect.h };

        // Recorte: só aparece o que cai dentro da área.
        let (rx, ry) = (self.px(rect.x) + self.offset.0, self.px(rect.y) + self.offset.1);
        let (pw, ph) = (self.px(rect.w).max(1), self.px(rect.h).max(1));
        self.list.clip_start(rx, ry, pw, ph);
        let mut child = Ui {
            list: &mut *self.list,
            offset: (rx, ry),
            text: &mut *self.text,
            theme: self.theme,
            input: self.input,
            mem: &mut *self.mem,
            scale: self.scale,
            origin: (self.origin.0 + rect.x, self.origin.1 + rect.y),
            // O conteúdo começa `scroll` pontos à esquerda do canto visível.
            area: Rect::new(-scroll, 0.0, f32::MAX / 4.0, content_h),
            cursor: (-scroll, 0.0),
            horizontal: false,
            row_height: 0.0,
            counter: 0,
            id_salt: id,
            in_overlay: self.in_overlay,
        };
        let content_width = f(&mut child);
        self.mem.content_height.insert(id, content_width);
        self.apply_wheel(id, hovered, scroll, (content_width - rect.w).max(0.0));
        self.list.clip_end();

        if scrollable {
            let (thumb_x, thumb_w) = thumb_span(scroll, rect.w, content);
            let color = if bar_resp.pressed || bar_resp.hovered {
                SCROLL_THUMB_HOVER
            } else {
                SCROLL_THUMB
            };
            self.fill(
                Rect::new(rect.x + thumb_x, bar.y + 3.0, thumb_w, SCROLLBAR_H - 6.0),
                color,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::input::Input;
    use crate::ui::{Memory, Rect};
    use crate::widgets::tests::{at, frame};

    #[test]
    fn rodinha_rola_para_os_lados() {
        let mut mem = Memory::default();
        // Conteúdo de 1000 de largura numa janela de 400: a rodinha leva a 100.
        let draw = |ui: &mut crate::Ui| {
            let mut first_x = 0.0;
            ui.scroll_area_horizontal("list", |ui| {
                first_x = ui.area_rect().x;
                ui.fill(
                    Rect::new(ui.area_rect().x, 0.0, 1000.0, 10.0),
                    clover_config::Color::hex(0x123456),
                );
                1000.0
            });
            first_x
        };
        frame(&mut mem, &at(100.0, 100.0), draw);
        let wheel = Input {
            scroll: 100.0,
            ..at(100.0, 100.0)
        };
        frame(&mut mem, &wheel, draw);
        let (first_x, _) = frame(&mut mem, &at(100.0, 100.0), draw);
        assert_eq!(first_x, -100.0);
        // Não passa do fim (1000 - 400 = 600).
        let far = Input {
            scroll: 5000.0,
            ..at(100.0, 100.0)
        };
        frame(&mut mem, &far, draw);
        let (first_x, _) = frame(&mut mem, &at(100.0, 100.0), draw);
        assert_eq!(first_x, -600.0);
    }
}
