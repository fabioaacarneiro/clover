//! Botões de opção lado a lado (como os "radio buttons" do Windows numa linha), para
//! as caixas de diálogo. O menu suspenso do `clover-ui` abre a lista empurrando o
//! resto para baixo, e numa caixa de tamanho fixo os botões de baixo saíam dela; os
//! botões de opção ocupam sempre o mesmo espaço. Quando não cabem numa linha,
//! continuam na de baixo.

use clover_ui::{Rect, Ui};

use crate::style::TEXT;

/// Altura de uma linha de opções.
const LINE_H: f32 = 26.0;
/// O círculo (20 pontos) e o espaço até o texto.
const CIRCLE_W: f32 = 28.0;
/// Espaço entre uma opção e a próxima.
const GAP: f32 = 18.0;
/// Folga depois do texto (sem ela, o texto da largura exata ganha "…").
const TEXT_SLACK: f32 = 8.0;

/// Onde fica cada opção, a partir de (0, 0), com a largura do texto de cada uma
/// (`text_widths`) e a largura disponível. Devolve os retângulos e a altura total.
pub fn layout(text_widths: &[f32], available: f32) -> (Vec<Rect>, f32) {
    let mut rects = Vec::new();
    let (mut x, mut y) = (0.0, 0.0);
    for text_w in text_widths {
        let w = CIRCLE_W + text_w + TEXT_SLACK;
        // Não cabe nesta linha (e não é a primeira dela): vai para a de baixo.
        if x > 0.0 && x + w > available {
            x = 0.0;
            y += LINE_H;
        }
        rects.push(Rect::new(x, y, w, LINE_H));
        x += w + GAP;
    }
    (rects, y + LINE_H)
}

/// As opções lado a lado; clicar escolhe. Devolve se a escolha mudou.
pub fn choice_row(ui: &mut Ui, options: &[&str], selected: &mut usize) -> bool {
    let (start_x, start_y) = ui.cursor();
    let available = ui.available_width();
    let mut widths = Vec::new();
    for option in options {
        widths.push(ui.measure(option, TEXT).0);
    }
    let (rects, height) = layout(&widths, available);
    ui.allocate(available, height);
    let colors = ui.theme().colors.clone();
    let mut changed = false;
    for (index, option) in options.iter().enumerate() {
        let r = rects[index];
        let rect = Rect::new(start_x + r.x, start_y + r.y, r.w, r.h);
        let id = ui.next_id(option);
        if ui.interact(id, rect).clicked && *selected != index {
            *selected = index;
            changed = true;
        }
        // O círculo; o miolo azul marca a escolhida (igual ao `radio_group`).
        let (cx, cy) = (rect.x + 10.0, rect.y + 12.0);
        let chosen = *selected == index;
        let ring = if chosen { colors.accent } else { colors.window_text };
        ui.circle(cx, cy, 10.0, 2.0, ring);
        if chosen {
            ui.circle(cx, cy, 5.0, 0.0, colors.accent);
        }
        ui.draw_text_in(option, rect, rect.x + CIRCLE_W, TEXT, colors.window_text);
    }
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opcoes_quebram_a_linha_quando_nao_cabem() {
        let (rects, height) = layout(&[40.0, 40.0, 40.0], 200.0);
        // Cada uma tem 76 de largura: 76 + 18 + 76 = 170 cabe; a terceira (até 264)
        // vai para baixo.
        assert_eq!(rects[0].x, 0.0);
        assert_eq!(rects[1].x, 94.0);
        assert_eq!((rects[2].x, rects[2].y), (0.0, LINE_H));
        assert_eq!(height, LINE_H * 2.0);
        // Uma opção mais larga que tudo fica sozinha na primeira linha.
        let (rects, height) = layout(&[500.0], 200.0);
        assert_eq!((rects[0].x, rects[0].y), (0.0, 0.0));
        assert_eq!(height, LINE_H);
    }
}
