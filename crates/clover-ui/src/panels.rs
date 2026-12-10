//! Painéis presos às bordas (barra de status, painel de detalhes, árvore de pastas)
//! com divisor arrastável, e a caixa de diálogo dentro da janela.
//!
//! Como o `sidebar`, cada painel tira um pedaço da área e o resto do `ui` continua
//! sendo o que sobrou:
//!
//! ```ignore
//! ui.bottom_panel(22.0, bg, |ui| ui.label("3 items"));        // barra de status
//! ui.resizable_bottom_panel("details", &mut self.details_h, 60.0, 300.0, bg, |ui| ...);
//! ui.resizable_sidebar("tree", &mut self.tree_w, 120.0, 500.0, bg, |ui| ...);
//! // o que vier agora fica no meio
//! ```

use clover_config::Color;

use crate::input::Key;
use crate::ui::{Rect, Ui};
use crate::widgets::TEXT;

/// Largura da faixa que pega o mouse para arrastar um divisor (pontos).
const HANDLE: f32 = 5.0;
/// Altura da barra de título da caixa de diálogo e largura do botão de fechar
/// (as medidas dos botões das janelas, D7).
const DIALOG_TITLE_H: f32 = 32.0;
const CLOSE_W: f32 = 46.0;
/// Cores da caixa de diálogo: borda, barra de título e fechar vermelho (D7).
const DIALOG_BORDER: Color = Color::hex(0x5A5A5A);
const DIALOG_BG: Color = Color::hex(0x2B2B2B);
const DIALOG_TITLE_BG: Color = Color::hex(0x000000);
const CLOSE_HOVER: Color = Color::hex(0xE81123);

impl Ui<'_> {
    /// Painel de `height` pontos preso embaixo (barra de status). Depois desta
    /// chamada, o resto do `ui` é o que fica acima dele.
    pub fn bottom_panel(&mut self, height: f32, bg: Color, f: impl FnOnce(&mut Ui)) {
        let area = self.area_rect();
        let rect = Rect::new(area.x, area.y + area.h - height, area.w, height);
        self.fill(rect, bg);
        self.sub_area(rect, 3, f);
        self.area = Rect::new(area.x, area.y, area.w, area.h - height);
    }

    /// Painel preso embaixo com a borda de cima arrastável: `height` muda com o
    /// arrastar, entre `min` e `max`.
    pub fn resizable_bottom_panel(
        &mut self,
        id_name: &str,
        height: &mut f32,
        min: f32,
        max: f32,
        bg: Color,
        f: impl FnOnce(&mut Ui),
    ) {
        let area = self.area_rect();
        let bottom = area.y + area.h;
        let id = self.stable_id(id_name);
        let handle = Rect::new(area.x, bottom - *height - HANDLE / 2.0, area.w, HANDLE);
        let resp = self.interact(id, handle);
        if resp.down_or_clicked()
            && let Some((_, y)) = self.pointer()
        {
            *height = drag_size(bottom - y, min, max);
            self.request_repaint();
        }
        *height = height.clamp(min, max.max(min));
        let rect = Rect::new(area.x, bottom - *height, area.w, *height);
        self.fill(rect, bg);
        self.sub_area(rect, 4, f);
        let line = self.theme().colors.control_border;
        self.fill(Rect::new(rect.x, rect.y, rect.w, 1.0), line);
        self.area = Rect::new(area.x, area.y, area.w, area.h - *height);
    }

    /// Coluna da esquerda com a borda da direita arrastável: `width` muda com o
    /// arrastar, entre `min` e `max`. Depois desta chamada, o resto do `ui` é a
    /// parte da direita.
    pub fn resizable_sidebar(
        &mut self,
        id_name: &str,
        width: &mut f32,
        min: f32,
        max: f32,
        bg: Color,
        f: impl FnOnce(&mut Ui),
    ) {
        // Começa onde o layout está (embaixo do que já foi desenhado, como o `sidebar`).
        let full = self.area_rect();
        let top = self.cursor().1;
        let area = Rect::new(full.x, top, full.w, full.y + full.h - top);
        let id = self.stable_id(id_name);
        let handle = Rect::new(area.x + *width - HANDLE / 2.0, area.y, HANDLE, area.h);
        let resp = self.interact(id, handle);
        if resp.down_or_clicked()
            && let Some((x, _)) = self.pointer()
        {
            *width = drag_size(x - area.x, min, max);
            self.request_repaint();
        }
        *width = width.clamp(min, max.max(min));
        let rect = Rect::new(area.x, area.y, *width, area.h);
        self.fill(rect, bg);
        self.sub_area(rect, 5, f);
        let line = self.theme().colors.control_border;
        self.fill(Rect::new(rect.x + rect.w - 1.0, rect.y, 1.0, rect.h), line);
        self.area = Rect::new(area.x + *width, area.y, area.w - *width, area.h);
        self.cursor = (self.area.x, self.area.y);
    }

    /// Caixa de diálogo de `width`×`height` pontos no meio da janela, numa camada
    /// por cima de tudo (o resto da janela não recebe o mouse enquanto ela está
    /// aberta). Barra de título preta com o título e o botão de fechar (vermelho com
    /// o mouse em cima); `f` desenha o conteúdo abaixo, com margem. Chamar depois de
    /// desenhar o resto da janela. Devolve `true` quando o usuário pediu para fechar
    /// (o botão ou `Esc`); quem fecha de fato é o app.
    pub fn dialog(&mut self, title: &str, width: f32, height: f32, f: impl FnOnce(&mut Ui)) -> bool {
        let (window_w, window_h) = self.window_size();
        let (w, h) = (width.min(window_w), height.min(window_h));
        let rect = Rect::new(
            ((window_w - w) / 2.0).round(),
            ((window_h - h) / 2.0).round(),
            w,
            h,
        );
        let mut close = self.key_pressed(Key::Escape);
        self.overlay(rect, true, |ui| {
            ui.fill(rect, DIALOG_BG);
            ui.stroke(rect, 1.0, DIALOG_BORDER);
            let title_bar = Rect::new(rect.x + 1.0, rect.y + 1.0, rect.w - 2.0, DIALOG_TITLE_H);
            ui.fill(title_bar, DIALOG_TITLE_BG);
            ui.draw_text_in(title, title_bar, title_bar.x + 12.0, TEXT, Color::hex(0xFFFFFF));
            close |= close_button(ui, title_bar);
            let content = Rect::new(
                rect.x + 16.0,
                title_bar.y + title_bar.h + 12.0,
                rect.w - 32.0,
                rect.h - DIALOG_TITLE_H - 28.0,
            );
            ui.region(content, f);
        });
        close
    }
}

/// O "X" no canto direito da barra de título da caixa de diálogo. Devolve se foi
/// clicado.
fn close_button(ui: &mut Ui, title_bar: Rect) -> bool {
    let rect = Rect::new(
        title_bar.x + title_bar.w - CLOSE_W,
        title_bar.y,
        CLOSE_W,
        title_bar.h,
    );
    let id = ui.next_id("dialog-close");
    let resp = ui.interact(id, rect);
    if resp.hovered {
        ui.fill(rect, CLOSE_HOVER);
    }
    // O X de 10×10 pontos em traços de 1 ponto, no meio do botão.
    let (x, y) = (
        (rect.x + rect.w / 2.0 - 5.0).round(),
        (rect.y + rect.h / 2.0 - 5.0).round(),
    );
    let white = Color::hex(0xFFFFFF);
    for i in 0..10 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + i, 1.0, 1.0), white);
        ui.fill(Rect::new(x + 9.0 - i, y + i, 1.0, 1.0), white);
    }
    resp.clicked
}

/// O tamanho de um painel arrastado até `wanted`, dentro dos limites.
fn drag_size(wanted: f32, min: f32, max: f32) -> f32 {
    wanted.clamp(min, max.max(min)).round()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Input;
    use crate::ui::Memory;
    use crate::widgets::tests::{at, frame};

    fn pressed_at(x: f32, y: f32) -> Input {
        Input {
            pressed: true,
            button_down: true,
            ..at(x, y)
        }
    }

    fn holding_at(x: f32, y: f32) -> Input {
        Input {
            button_down: true,
            ..at(x, y)
        }
    }

    /// Um quadro com a coluna arrastável; devolve onde começa a parte da direita.
    fn sidebar_frame(mem: &mut Memory, input: &Input, width: &mut f32) -> f32 {
        let bg = Color::hex(0x202020);
        let (right_x, _) = frame(mem, input, |ui| {
            ui.resizable_sidebar("tree", width, 50.0, 200.0, bg, |_| {});
            ui.area_rect().x
        });
        right_x
    }

    #[test]
    fn coluna_comeca_embaixo_do_que_ja_foi_desenhado() {
        let bg = Color::hex(0x202020);
        let ((tree_top, right_top), _) = frame(&mut Memory::default(), &at(0.0, 0.0), |ui| {
            ui.allocate_tight(0.0, 40.0);
            let mut width = 100.0;
            let mut tree_top = 0.0;
            ui.resizable_sidebar("tree", &mut width, 50.0, 200.0, bg, |ui| {
                tree_top = ui.area_rect().y
            });
            (tree_top, ui.area_rect().y)
        });
        assert_eq!(tree_top, 40.0);
        assert_eq!(right_top, 40.0);
    }

    #[test]
    fn arrastar_a_borda_da_coluna() {
        let mut mem = Memory::default();
        let mut width = 100.0;
        // Aperta na borda (x = 100) e arrasta até 150: a coluna acompanha.
        sidebar_frame(&mut mem, &pressed_at(100.0, 50.0), &mut width);
        let right_x = sidebar_frame(&mut mem, &holding_at(150.0, 60.0), &mut width);
        assert_eq!(width, 150.0);
        assert_eq!(right_x, 150.0);
        // Não passa do máximo nem do mínimo.
        sidebar_frame(&mut mem, &holding_at(390.0, 60.0), &mut width);
        assert_eq!(width, 200.0);
        sidebar_frame(&mut mem, &holding_at(5.0, 60.0), &mut width);
        assert_eq!(width, 50.0);
        // Apertar longe da borda não arrasta.
        let mut mem = Memory::default();
        let mut other = 100.0;
        sidebar_frame(&mut mem, &pressed_at(300.0, 50.0), &mut other);
        sidebar_frame(&mut mem, &holding_at(150.0, 60.0), &mut other);
        assert_eq!(other, 100.0);
    }

    /// Um quadro com a barra de status (20) e o painel arrastável acima dela;
    /// devolve a área que sobra.
    fn bottom_frame(mem: &mut Memory, input: &Input, height: &mut f32) -> Rect {
        let bg = Color::hex(0x202020);
        let (rest, _) = frame(mem, input, |ui| {
            ui.bottom_panel(20.0, bg, |_| {});
            ui.resizable_bottom_panel("details", height, 40.0, 200.0, bg, |_| {});
            ui.area_rect()
        });
        rest
    }

    #[test]
    fn painel_de_baixo_arrastavel_e_fixo() {
        let mut mem = Memory::default();
        let mut height = 80.0;
        // Janela de 300 de altura: barra de status de 20, painel de 80 acima dela
        // (borda em y = 200). Arrastar a borda até y = 150 deixa o painel com 130.
        let rest = bottom_frame(&mut mem, &at(10.0, 10.0), &mut height);
        assert_eq!(rest.h, 200.0);
        bottom_frame(&mut mem, &pressed_at(10.0, 200.0), &mut height);
        let rest = bottom_frame(&mut mem, &holding_at(10.0, 150.0), &mut height);
        assert_eq!(height, 130.0);
        assert_eq!(rest.h, 150.0);
    }

    #[test]
    fn caixa_de_dialogo_tapa_a_janela_e_fecha() {
        let mut mem = Memory::default();
        // Um botão no canto e a caixa no meio (400×300 → caixa 200×100 em 100,100).
        let mut run = |input: &Input| {
            let (out, pm) = frame(&mut mem, input, |ui| {
                let button = ui.button("Behind").clicked;
                let close = ui.dialog("Rename", 200.0, 100.0, |ui| ui.label("New name"));
                (button, close)
            });
            (out, pm)
        };
        let (_, pm) = run(&at(0.0, 0.0));
        // Barra de título preta e borda.
        assert_eq!(clover_draw::pixel(&pm, 120, 110), Some(Color::hex(0x000000)));
        assert_eq!(clover_draw::pixel(&pm, 100, 150), Some(DIALOG_BORDER));
        // Clicar no botão de trás não funciona com a caixa aberta.
        run(&pressed_at(10.0, 10.0));
        let ((button, _), _) = run(&Input {
            released: true,
            ..at(10.0, 10.0)
        });
        assert!(!button);
        // O X (no canto direito da barra de título) pede para fechar; Esc também.
        let (_, pm) = run(&at(280.0, 115.0));
        assert_eq!(clover_draw::pixel(&pm, 260, 105), Some(CLOSE_HOVER));
        run(&pressed_at(280.0, 115.0));
        let ((_, close), _) = run(&Input {
            released: true,
            ..at(280.0, 115.0)
        });
        assert!(close);
        let ((_, close), _) = run(&Input {
            keys: vec![Key::Escape],
            ..at(0.0, 0.0)
        });
        assert!(close);
    }
}
