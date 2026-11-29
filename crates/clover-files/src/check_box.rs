//! O quadradinho de marcar das caixas de diálogo (Select Columns, permissões nas
//! propriedades): azul com o "✓" branco quando ligado, só o contorno quando não.

use clover_ui::{Color, Rect, Ui};

use crate::style::TEXT_COLOR;

/// Desenha o quadradinho em `rect` (18×18 pontos).
pub fn draw_check_box(ui: &mut Ui, rect: Rect, on: bool) {
    if !on {
        ui.stroke(rect, 1.0, TEXT_COLOR);
        return;
    }
    let accent = ui.theme().colors.accent;
    ui.fill(rect, accent);
    // O "✓" em traços de 1 ponto: a perninha curta descendo, a comprida subindo.
    let white = Color::hex(0xFFFFFF);
    let (x, y) = (rect.x + 4.0, rect.y + 9.0);
    for i in 0..3 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + i, 1.0, 1.0), white);
    }
    for i in 0..7 {
        let i = i as f32;
        ui.fill(Rect::new(x + 2.0 + i, y + 2.0 - i, 1.0, 1.0), white);
    }
}
