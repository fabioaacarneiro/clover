//! Os ícones do app Configurações (categorias, páginas, Home, voltar e busca),
//! desenhados por código com traços finos na grade de 16×16, no mesmo jeito dos
//! ícones das barras de ferramentas (`tool_icons`). Nada copiado da Microsoft (D8):
//! são formas simples que lembram o objeto (monitor, alto-falante, globo...).

use tiny_skia::{Path, Pixmap};

use crate::Color;
use crate::tool_icons::{Shapes, stroke_paths};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingsIcon {
    // Categorias da página inicial.
    System,
    Devices,
    Network,
    Personalization,
    Apps,
    Accounts,
    // Páginas.
    Display,
    Sound,
    Power,
    Multitasking,
    About,
    Bluetooth,
    Mouse,
    Keyboard,
    Shortcuts,
    Wifi,
    Background,
    Colors,
    Taskbar,
    Fonts,
    Startup,
    Users,
    // Navegação.
    Home,
    Back,
    Search,
}

/// Desenha o ícone com o canto em `(x, y)` (pixels) e `size` pixels de lado.
pub fn draw_settings_icon(pm: &mut Pixmap, icon: SettingsIcon, x: f32, y: f32, size: f32, color: Color) {
    stroke_paths(pm, &icon_paths(icon), x, y, size, color);
}

/// Os traços de um ícone, na grade de 16×16 (coordenadas inteiras = meio do pixel).
pub fn icon_paths(icon: SettingsIcon) -> Vec<Path> {
    let mut s = Shapes::default();
    match icon {
        // Notebook: tela e a base mais larga.
        SettingsIcon::System => {
            s.rect(2.0, 3.0, 11.0, 7.0);
            s.line(&[(0.0, 12.0), (15.0, 12.0)]);
        }
        // Teclado e mouse lado a lado.
        SettingsIcon::Devices => {
            s.rect(0.0, 6.0, 9.0, 6.0);
            s.line(&[(2.0, 9.0), (7.0, 9.0)]);
            s.rect(11.0, 5.0, 4.0, 7.0);
            s.line(&[(13.0, 5.0), (13.0, 7.0)]);
        }
        // Globo: círculo, meridiano e duas linhas.
        SettingsIcon::Network => globe(&mut s),
        // Pincel: o cabo inclinado e a ponta.
        SettingsIcon::Personalization => {
            s.line(&[(14.0, 1.0), (7.0, 8.0)]);
            s.line(&[
                (5.0, 8.0),
                (7.0, 10.0),
                (5.0, 13.0),
                (1.0, 14.0),
                (2.0, 10.0),
                (5.0, 8.0),
            ]);
        }
        // Lista de apps: três linhas com um quadradinho cada.
        SettingsIcon::Apps => {
            for y in [2.0, 7.0, 12.0] {
                s.rect(1.0, y, 2.0, 2.0);
                s.line(&[(6.0, y + 1.0), (14.0, y + 1.0)]);
            }
        }
        // Pessoa: cabeça e ombros.
        SettingsIcon::Accounts => person(&mut s, 7.5, 4.5, 3.5),
        // Monitor no pé.
        SettingsIcon::Display => {
            s.rect(1.0, 2.0, 13.0, 9.0);
            s.line(&[(7.0, 11.0), (7.0, 13.0)]);
            s.line(&[(4.0, 13.0), (10.0, 13.0)]);
        }
        // Alto-falante e duas ondas.
        SettingsIcon::Sound => {
            s.line(&[
                (1.0, 5.0),
                (4.0, 5.0),
                (8.0, 1.0),
                (8.0, 14.0),
                (4.0, 10.0),
                (1.0, 10.0),
                (1.0, 5.0),
            ]);
            s.arc(8.0, 7.5, 3.5, -50.0, 50.0);
            s.arc(8.0, 7.5, 6.5, -50.0, 50.0);
        }
        // O símbolo de ligar: um anel aberto em cima e o traço no meio.
        SettingsIcon::Power => {
            s.arc(7.5, 8.0, 6.0, 130.0, 410.0);
            s.line(&[(7.5, 1.0), (7.5, 7.5)]);
        }
        // Duas janelas, uma atrás da outra.
        SettingsIcon::Multitasking => {
            s.rect(4.0, 1.0, 10.0, 8.0);
            s.line(&[(4.0, 3.0), (14.0, 3.0)]);
            s.line(&[(1.0, 5.0), (1.0, 14.0), (11.0, 14.0), (11.0, 11.0)]);
        }
        // "i" num círculo.
        SettingsIcon::About => {
            s.circle(7.5, 7.5, 6.5);
            s.line(&[(7.5, 6.0), (7.5, 11.0)]);
            s.line(&[(7.5, 4.0), (7.5, 4.5)]);
        }
        // A runa do Bluetooth.
        SettingsIcon::Bluetooth => {
            s.line(&[
                (4.0, 4.0),
                (11.0, 10.0),
                (7.0, 14.0),
                (7.0, 1.0),
                (11.0, 5.0),
                (4.0, 11.0),
            ]);
        }
        // Mouse: o corpo e a divisão dos botões.
        SettingsIcon::Mouse => {
            s.rect(4.0, 1.0, 7.0, 13.0);
            s.line(&[(4.0, 6.0), (11.0, 6.0)]);
            s.line(&[(7.5, 1.0), (7.5, 6.0)]);
        }
        SettingsIcon::Keyboard => keyboard(&mut s),
        // Teclado com uma tecla destacada (o atalho).
        SettingsIcon::Shortcuts => {
            keyboard(&mut s);
            s.rect(1.0, 0.0, 4.0, 2.0);
        }
        // Três arcos e o ponto.
        SettingsIcon::Wifi => {
            for radius in [3.0, 7.0, 11.0] {
                s.arc(7.5, 13.0, radius, 45.0, 135.0);
            }
            s.line(&[(7.0, 13.0), (8.0, 13.0)]);
        }
        // Quadro com montanha e sol.
        SettingsIcon::Background => {
            s.rect(0.0, 2.0, 15.0, 11.0);
            s.line(&[(1.0, 12.0), (6.0, 7.0), (9.0, 10.0), (11.0, 8.0), (14.0, 11.0)]);
            s.circle(11.0, 5.0, 1.5);
        }
        // Paleta: o contorno e três pingos.
        SettingsIcon::Colors => {
            // O contorno com o encaixe do dedo embaixo (o arco pula de 240° a 300°).
            s.arc(7.5, 7.5, 6.5, 300.0, 600.0);
            s.line(&[(4.25, 13.13), (7.5, 10.5), (10.75, 13.13)]);
            s.circle(5.0, 5.0, 1.0);
            s.circle(9.0, 4.0, 1.0);
            s.circle(4.5, 9.5, 1.0);
        }
        // Tela com a barra embaixo.
        SettingsIcon::Taskbar => {
            s.rect(0.0, 2.0, 15.0, 11.0);
            s.line(&[(0.0, 10.0), (15.0, 10.0)]);
            s.line(&[(2.0, 12.0), (3.0, 12.0)]);
        }
        // A letra "A".
        SettingsIcon::Fonts => {
            s.line(&[(2.0, 14.0), (7.5, 1.0), (13.0, 14.0)]);
            s.line(&[(4.5, 9.0), (10.5, 9.0)]);
        }
        // Janela com o "play" (o que abre ao entrar).
        SettingsIcon::Startup => {
            s.rect(0.0, 1.0, 15.0, 13.0);
            s.line(&[(6.0, 4.0), (11.0, 7.5), (6.0, 11.0), (6.0, 4.0)]);
        }
        // Duas pessoas.
        SettingsIcon::Users => {
            person(&mut s, 5.0, 5.0, 2.5);
            s.circle(11.5, 4.0, 2.0);
            s.line(&[(10.0, 8.0), (13.0, 8.0), (15.0, 11.0)]);
        }
        // Casa: telhado e paredes com a porta.
        SettingsIcon::Home => {
            s.line(&[(0.0, 8.0), (7.5, 1.0), (15.0, 8.0)]);
            s.line(&[(2.0, 6.0), (2.0, 14.0), (13.0, 14.0), (13.0, 6.0)]);
            s.line(&[(6.0, 14.0), (6.0, 10.0), (9.0, 10.0), (9.0, 14.0)]);
        }
        SettingsIcon::Back => {
            s.line(&[(1.0, 7.0), (14.0, 7.0)]);
            s.line(&[(6.0, 2.0), (1.0, 7.0), (6.0, 12.0)]);
        }
        // Lupa com o cabo para baixo à direita (como a busca do Windows 10).
        SettingsIcon::Search => {
            s.circle(6.0, 6.0, 5.0);
            s.line(&[(10.0, 10.0), (14.0, 14.0)]);
        }
    }
    s.paths
}

fn globe(s: &mut Shapes) {
    s.circle(7.5, 7.5, 6.5);
    s.line(&[(1.0, 7.5), (14.0, 7.5)]);
    // O meridiano: uma elipse estreita feita de dois arcos achatados.
    s.line(&[(7.5, 1.0), (5.0, 4.0), (4.5, 7.5), (5.0, 11.0), (7.5, 14.0)]);
    s.line(&[(7.5, 1.0), (10.0, 4.0), (10.5, 7.5), (10.0, 11.0), (7.5, 14.0)]);
}

/// Pessoa: cabeça (círculo) com o centro em `(cx, cy)` e os ombros embaixo.
fn person(s: &mut Shapes, cx: f32, cy: f32, radius: f32) {
    s.circle(cx, cy, radius);
    let top = cy + radius + 2.0;
    let half = radius + 2.5;
    s.line(&[
        (cx - half - 1.0, 14.0),
        (cx - half, top),
        (cx + half, top),
        (cx + half + 1.0, 14.0),
    ]);
}

fn keyboard(s: &mut Shapes) {
    s.rect(0.0, 3.0, 15.0, 10.0);
    for x in [3.0, 6.0, 9.0, 12.0] {
        s.line(&[(x, 6.0), (x, 6.0)]);
        s.line(&[(x, 8.0), (x, 8.0)]);
    }
    s.line(&[(4.0, 10.0), (11.0, 10.0)]);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    const ALL: [SettingsIcon; 25] = [
        SettingsIcon::System,
        SettingsIcon::Devices,
        SettingsIcon::Network,
        SettingsIcon::Personalization,
        SettingsIcon::Apps,
        SettingsIcon::Accounts,
        SettingsIcon::Display,
        SettingsIcon::Sound,
        SettingsIcon::Power,
        SettingsIcon::Multitasking,
        SettingsIcon::About,
        SettingsIcon::Bluetooth,
        SettingsIcon::Mouse,
        SettingsIcon::Keyboard,
        SettingsIcon::Shortcuts,
        SettingsIcon::Wifi,
        SettingsIcon::Background,
        SettingsIcon::Colors,
        SettingsIcon::Taskbar,
        SettingsIcon::Fonts,
        SettingsIcon::Startup,
        SettingsIcon::Users,
        SettingsIcon::Home,
        SettingsIcon::Back,
        SettingsIcon::Search,
    ];

    #[test]
    fn todos_desenham_em_escala_1_e_2() {
        for icon in ALL {
            for size in [16u32, 32] {
                let mut pm = Pixmap::new(size, size).unwrap();
                draw_settings_icon(&mut pm, icon, 0.0, 0.0, size as f32, Color::hex(0xFFFFFF));
                let painted = pm.pixels().iter().filter(|p| p.alpha() > 0).count();
                assert!(painted > 4, "{icon:?} em {size} não desenhou nada");
            }
        }
    }

    #[test]
    fn traco_reto_fica_nitido() {
        // A linha do "voltar" (y = 7) cai inteira na linha 7 de pixels, opaca; em
        // escala 2, nas linhas 14 e 15.
        let white = Color::hex(0xFFFFFF);
        let mut pm = Pixmap::new(16, 16).unwrap();
        draw_settings_icon(&mut pm, SettingsIcon::Back, 0.0, 0.0, 16.0, white);
        assert_eq!(pixel(&pm, 10, 7), Some(white));
        assert_eq!(pixel(&pm, 10, 6).unwrap().a, 0);
        let mut pm = Pixmap::new(32, 32).unwrap();
        draw_settings_icon(&mut pm, SettingsIcon::Back, 0.0, 0.0, 32.0, white);
        assert_eq!(pixel(&pm, 20, 14), Some(white));
        assert_eq!(pixel(&pm, 20, 15), Some(white));
    }
}
