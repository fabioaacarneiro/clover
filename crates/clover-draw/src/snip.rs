//! A barra do recorte de tela (Win+Shift+S), como a do Windows 10 sem efeitos: um
//! retângulo escuro no alto da tela, no meio, com os botões dos modos (retângulo,
//! janela, tela inteira) e o de fechar. O modo escolhido fica com o fundo mais claro.
//! Ícones desenhados por código (D8).

use clover_config::Theme;

use crate::draw_list::DrawList;
use crate::tool_icons::{ToolIcon, draw_tool_icon};

/// Lado de cada botão, em pontos lógicos.
pub const BUTTON: i32 = 46;
/// Tamanho do ícone dentro do botão.
const ICON: i32 = 16;

/// Os botões da barra, da esquerda para a direita.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnipButton {
    Rect,
    Window,
    Fullscreen,
    Close,
}

pub const BUTTONS: [SnipButton; 4] = [
    SnipButton::Rect,
    SnipButton::Window,
    SnipButton::Fullscreen,
    SnipButton::Close,
];

/// Largura da barra inteira.
pub fn toolbar_width() -> i32 {
    BUTTON * BUTTONS.len() as i32
}

/// O canto da barra: no alto do monitor, no meio da largura (`x`, `y`, `w` do monitor).
pub fn toolbar_position(output_x: i32, output_y: i32, output_w: i32) -> (i32, i32) {
    (output_x + (output_w - toolbar_width()) / 2, output_y)
}

/// O botão em `(x, y)`, relativo ao canto da barra.
pub fn button_at(x: i32, y: i32) -> Option<SnipButton> {
    let inside_height = (0..BUTTON).contains(&y);
    if x < 0 || !inside_height {
        return None;
    }
    BUTTONS.get((x / BUTTON) as usize).copied()
}

fn icon_of(button: SnipButton) -> ToolIcon {
    match button {
        SnipButton::Rect => ToolIcon::SnipRect,
        SnipButton::Window => ToolIcon::SnipWindow,
        SnipButton::Fullscreen => ToolIcon::SnipFullscreen,
        // O "X" do apagar serve de fechar.
        SnipButton::Close => ToolIcon::Delete,
    }
}

/// Desenha a barra em `scale`. `selected`: o modo atual; `hover`: o botão com o mouse.
pub fn render(theme: &Theme, scale: f64, selected: SnipButton, hover: Option<SnipButton>) -> DrawList {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let colors = &theme.colors;
    let mut list = DrawList::new(px(toolbar_width()) as u32, px(BUTTON) as u32);
    list.rect(0, 0, px(toolbar_width()), px(BUTTON), colors.menu);
    for (i, button) in BUTTONS.iter().enumerate() {
        let x = i as i32 * BUTTON;
        let background = if *button == selected {
            Some(colors.control_hover)
        } else if Some(*button) == hover {
            Some(colors.menu_hover)
        } else {
            None
        };
        if let Some(color) = background {
            // Bordas arredondadas uma a uma: os botões vizinhos não deixam fresta.
            list.rect(px(x), 0, px(x + BUTTON) - px(x), px(BUTTON), color);
        }
        let icon_x = px(x + (BUTTON - ICON) / 2);
        let icon_y = px((BUTTON - ICON) / 2);
        let size = px(ICON);
        let color = colors.menu_text;
        let icon = icon_of(*button);
        list.shape(icon_x, icon_y, size, size, |pm| {
            draw_tool_icon(pm, icon, 0.0, 0.0, size as f32, color)
        });
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::Text;

    #[test]
    fn botoes_da_barra() {
        assert_eq!(toolbar_width(), 184);
        assert_eq!(button_at(0, 0), Some(SnipButton::Rect));
        assert_eq!(button_at(50, 10), Some(SnipButton::Window));
        assert_eq!(button_at(183, 45), Some(SnipButton::Close));
        assert_eq!(button_at(184, 10), None);
        assert_eq!(button_at(10, 46), None);
        assert_eq!(button_at(-1, 10), None);
    }

    #[test]
    fn barra_no_meio_do_alto() {
        assert_eq!(toolbar_position(0, 0, 1280), (548, 0));
        assert_eq!(toolbar_position(1280, 0, 1920), (1280 + 868, 0));
    }

    #[test]
    fn modo_escolhido_mais_claro() {
        let theme = Theme::default();
        let mut text = Text::new();
        let list = render(&theme, 1.0, SnipButton::Window, None);
        let pm = list.to_pixmap(&mut text);
        let pixel = |x: u32, y: u32| {
            let p = pm.pixel(x, y).unwrap();
            (p.red(), p.green(), p.blue())
        };
        let (menu, chosen) = (theme.colors.menu, theme.colors.control_hover);
        assert_eq!(pixel(2, 2), (menu.r, menu.g, menu.b));
        assert_eq!(pixel(BUTTON as u32 + 2, 2), (chosen.r, chosen.g, chosen.b));
    }
}
