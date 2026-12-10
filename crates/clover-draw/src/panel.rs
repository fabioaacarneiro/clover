//! Desenho do painel (a barra de tarefas do Windows 10, sem transparência):
//! botão Iniciar, botões dos apps só com o ícone, relógio e a faixa de "mostrar a
//! área de trabalho". Quem decide onde cada item fica é o compositor; aqui só se
//! desenha cada item no retângulo dado.

use clover_config::Theme;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::draw_list::DrawList;
use crate::text::{Style, Text};
use crate::{Color, sk};

/// Um item do painel e o estado dele.
pub enum ItemView<'a> {
    Start {
        hover: bool,
    },
    Task {
        /// Ícone já no tamanho (em pixels); sem ícone, a primeira letra do título.
        icon: Option<&'a Pixmap>,
        title: &'a str,
        /// É a janela em foco.
        active: bool,
        hover: bool,
        /// Pediu atenção (fundo inteiro laranja, `theme.colors.attention`).
        attention: bool,
    },
    Clock {
        time: &'a str,
        date: &'a str,
        hover: bool,
    },
    ShowDesktop {
        hover: bool,
    },
    /// Um ícone da bandeja de um app (StatusNotifierItem). Sem ícone, a inicial.
    TrayIcon {
        icon: Option<&'a Pixmap>,
        title: &'a str,
        hover: bool,
    },
    /// Um indicador da bandeja (rede, Bluetooth, volume, bateria).
    Indicator {
        indicator: crate::indicators::Indicator,
        hover: bool,
    },
}

/// Um item na posição `x` com largura `w` (pontos lógicos).
pub struct Placed<'a> {
    pub x: i32,
    pub w: i32,
    pub view: ItemView<'a>,
}

/// Tamanho do ícone dos apps no painel (pontos lógicos), como no Windows 10.
pub const TASK_ICON: i32 = 24;

/// Desenha o painel inteiro (`width`×`height` pontos lógicos, na escala `scale`).
pub fn render_panel(
    text: &mut Text,
    theme: &Theme,
    width: i32,
    height: i32,
    scale: f64,
    items: &[Placed],
) -> DrawList {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let (w, h) = (px(width).max(1), px(height).max(1));
    let mut list = DrawList::new(w as u32, h as u32);
    let c = &theme.colors;
    list.rect(0, 0, w, h, c.panel);
    for item in items {
        let (x0, x1) = (px(item.x), px(item.x + item.w));
        let area = [x0, 0, x1 - x0, h];
        match &item.view {
            ItemView::Start { hover } => draw_start(&mut list, area, *hover, scale, theme),
            ItemView::Task {
                icon,
                title,
                active,
                hover,
                attention,
            } => draw_task(
                &mut list,
                text,
                area,
                (*icon, title),
                (*active, *hover, *attention),
                scale,
                theme,
            ),
            ItemView::Clock { time, date, hover } => {
                draw_clock(&mut list, text, area, (time, date), *hover, scale, theme)
            }
            ItemView::TrayIcon { icon, title, hover } => {
                draw_tray_icon(&mut list, text, area, (*icon, title), *hover, scale, theme)
            }
            ItemView::Indicator { indicator, hover } => {
                if *hover {
                    list.rect(x0, 0, x1 - x0, h, c.panel_hover);
                }
                let (cx, cy) = ((x0 + x1) as f32 / 2.0, h as f32 / 2.0);
                // O símbolo numa imagem do tamanho do item.
                list.shape(x0, 0, x1 - x0, h, |pm| {
                    crate::indicators::draw_indicator(pm, *indicator, cx - x0 as f32, cy, scale as f32)
                });
            }
            ItemView::ShowDesktop { hover } => {
                if *hover {
                    list.rect(x0, 0, x1 - x0, h, c.panel_hover);
                }
                // Linha fina à esquerda separa a faixa do relógio.
                list.rect(x0, 0, px(1).max(1), h, Color::hex(0x5A5A5A));
            }
        }
    }
    list
}

/// Botão Iniciar: um trevo de quatro folhas branco, o símbolo do Clover (o logotipo
/// do Windows é marca registrada — decisão D8).
fn draw_start(list: &mut DrawList, area: [i32; 4], hover: bool, scale: f64, theme: &Theme) {
    let [x, y, w, h] = area;
    if hover {
        list.rect(x, y, w, h, theme.colors.panel_hover);
    }
    let radius = (8.0 * scale) as f32;
    let (cx, cy) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
    let leaves = clover_leaves(cx, cy, radius);
    let Some(stem) = clover_stem(cx, cy, radius) else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(sk(theme.colors.panel_text));
    let stem_stroke = Stroke {
        width: (1.5 * scale) as f32,
        ..Stroke::default()
    };
    // O trevo vai numa imagem do tamanho do botão (a lista leva a imagem).
    let shift = Transform::from_translate(-(x as f32), -(y as f32));
    list.shape(x, y, w, h, |pm| {
        // Cada pedaço é pintado sozinho: juntos num caminho só, as partes que se
        // sobrepõem (desenhadas em sentidos diferentes) virariam buracos.
        for piece in &leaves {
            pm.fill_path(piece, &paint, FillRule::Winding, shift, None);
        }
        pm.stroke_path(&stem, &paint, &stem_stroke, shift, None);
    });
}

/// As quatro folhas do trevo, cada uma um coração com a ponta no centro, nas
/// diagonais (como o trevo visto de cima). `radius` é a distância do centro até a
/// borda de fora das folhas. Volta os pedaços (círculos e triângulos) separados.
fn clover_leaves(cx: f32, cy: f32, radius: f32) -> Vec<tiny_skia::Path> {
    let mut pieces = Vec::new();
    // Cada lóbulo do coração é um círculo; os dois ficam lado a lado, longe do centro.
    let lobe = radius * 0.3;
    let distance = radius - lobe;
    for angle_degrees in [45.0_f32, 135.0, 225.0, 315.0] {
        let angle = angle_degrees.to_radians();
        // Direção da folha (para fora) e a de lado (perpendicular).
        let (out_x, out_y) = (angle.cos(), angle.sin());
        let (side_x, side_y) = (-out_y, out_x);
        let (leaf_x, leaf_y) = (cx + out_x * distance, cy + out_y * distance);
        let gap = lobe * 0.75;
        let lobe_a = (leaf_x + side_x * gap, leaf_y + side_y * gap);
        let lobe_b = (leaf_x - side_x * gap, leaf_y - side_y * gap);
        pieces.extend(PathBuilder::from_circle(lobe_a.0, lobe_a.1, lobe));
        pieces.extend(PathBuilder::from_circle(lobe_b.0, lobe_b.1, lobe));
        // O triângulo que liga os lóbulos à ponta, no centro do trevo.
        let edge = lobe + gap;
        let mut triangle = PathBuilder::new();
        triangle.move_to(leaf_x + side_x * edge, leaf_y + side_y * edge);
        triangle.line_to(leaf_x - side_x * edge, leaf_y - side_y * edge);
        triangle.line_to(cx, cy);
        triangle.close();
        pieces.extend(triangle.finish());
    }
    pieces
}

/// O cabinho do trevo: uma curva saindo do centro para baixo, no vão entre as duas
/// folhas de baixo, puxando para a direita no fim.
fn clover_stem(cx: f32, cy: f32, radius: f32) -> Option<tiny_skia::Path> {
    let mut path = PathBuilder::new();
    path.move_to(cx, cy);
    path.quad_to(
        cx + radius * 0.15,
        cy + radius * 0.7,
        cx + radius * 0.5,
        cy + radius * 1.05,
    );
    path.finish()
}

/// Tamanho do ícone da bandeja (pontos lógicos), como os do Windows 10.
pub const TRAY_ICON: i32 = 16;

/// Um ícone da bandeja: a imagem de 16 pontos no meio; sem ela, a inicial do título.
pub(crate) fn draw_tray_icon(
    list: &mut DrawList,
    text: &mut Text,
    area: [i32; 4],
    (icon, title): (Option<&Pixmap>, &str),
    hover: bool,
    scale: f64,
    theme: &Theme,
) {
    let [x, y, w, h] = area;
    let c = &theme.colors;
    if hover {
        list.rect(x, y, w, h, c.panel_hover);
    }
    let size = (TRAY_ICON as f64 * scale).round() as i32;
    let (ix, iy) = (x + (w - size) / 2, y + (h - size) / 2);
    if let Some(image) = icon {
        // A imagem pode ter outra proporção: centraliza pelo tamanho real dela.
        let (iw, ih) = (image.width() as i32, image.height() as i32);
        let (cx, cy) = (x + (w - iw) / 2, y + (h - ih) / 2);
        list.image(cx, cy, std::sync::Arc::new(image.clone()));
        return;
    }
    let letter: String = title.chars().next().unwrap_or('?').to_uppercase().collect();
    let style = Style {
        family: &theme.font,
        size: (11.0 * scale) as f32,
        color: c.panel_text,
    };
    list.rect(ix, iy, size, size, c.accent);
    let (lw, lh) = text.measure(&letter, &style);
    list.text(
        ix + ((size as f32 - lw) / 2.0) as i32,
        iy + ((size as f32 - lh) / 2.0) as i32,
        &letter,
        &style,
        None,
    );
}

/// Botão de um app: só o ícone; sublinhado na cor de destaque (app aberto) e fundo
/// mais claro quando é a janela em foco.
fn draw_task(
    list: &mut DrawList,
    text: &mut Text,
    area: [i32; 4],
    (icon, title): (Option<&Pixmap>, &str),
    (active, hover, attention): (bool, bool, bool),
    scale: f64,
    theme: &Theme,
) {
    let [x, y, w, h] = area;
    let c = &theme.colors;
    if attention {
        // Pedindo atenção: o botão inteiro laranja, fixo (sem piscar, D7).
        list.rect(x, y, w, h, c.attention);
    } else {
        if active {
            list.rect(x, y, w, h, Color::hex(0x333333));
        } else if hover {
            list.rect(x, y, w, h, c.panel_hover);
        }
        let line = (2.0 * scale).round().max(1.0) as i32;
        let inset = if active { 0 } else { (4.0 * scale) as i32 };
        list.rect(x + inset, y + h - line, w - 2 * inset, line, c.accent);
    }

    let size = (TASK_ICON as f64 * scale).round() as i32;
    let (ix, iy) = (x + (w - size) / 2, y + (h - size) / 2);
    match icon {
        Some(image) => {
            list.image(ix, iy, std::sync::Arc::new(image.clone()));
        }
        None => {
            // Sem ícone: um quadrado com a primeira letra do título.
            list.rect(ix, iy, size, size, c.accent);
            let letter: String = title.chars().next().unwrap_or('?').to_uppercase().collect();
            let style = Style {
                family: &theme.font,
                size: (14.0 * scale) as f32,
                color: c.panel_text,
            };
            let (lw, lh) = text.measure(&letter, &style);
            let lx = ix + ((size as f32 - lw) / 2.0) as i32;
            let ly = iy + ((size as f32 - lh) / 2.0) as i32;
            list.text(lx, ly, &letter, &style, None);
        }
    }
}

/// Relógio em duas linhas (hora em cima, data embaixo), centralizado.
fn draw_clock(
    list: &mut DrawList,
    text: &mut Text,
    area: [i32; 4],
    (time, date): (&str, &str),
    hover: bool,
    scale: f64,
    theme: &Theme,
) {
    let [x, y, w, h] = area;
    let c = &theme.colors;
    if hover {
        list.rect(x, y, w, h, c.panel_hover);
    }
    let style = Style {
        family: &theme.font,
        size: (theme.font_size as f64 * scale) as f32,
        color: c.panel_text,
    };
    let (tw, th) = text.measure(time, &style);
    let (dw, _) = text.measure(date, &style);
    let top = y + (h - 2 * th as i32) / 2;
    list.text(
        x + ((w as f32 - tw) / 2.0) as i32,
        top,
        time,
        &style,
        Some(w as f32),
    );
    list.text(
        x + ((w as f32 - dw) / 2.0) as i32,
        top + th as i32,
        date,
        &style,
        Some(w as f32),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    #[test]
    fn panel_pixels() {
        let theme = Theme::default();
        let mut text = Text::new();
        let items = [
            Placed {
                x: 0,
                w: 48,
                view: ItemView::Start { hover: false },
            },
            Placed {
                x: 48,
                w: 48,
                view: ItemView::Task {
                    icon: None,
                    title: "konsole",
                    active: true,
                    hover: false,
                    attention: false,
                },
            },
            Placed {
                x: 96,
                w: 48,
                view: ItemView::Task {
                    icon: None,
                    title: "files",
                    active: false,
                    hover: true,
                    attention: false,
                },
            },
            Placed {
                x: 144,
                w: 48,
                view: ItemView::Task {
                    icon: None,
                    title: "browser",
                    active: false,
                    hover: false,
                    attention: true,
                },
            },
            Placed {
                x: 795,
                w: 5,
                view: ItemView::ShowDesktop { hover: false },
            },
        ];
        let pm = render_panel(&mut text, &theme, 800, 40, 1.0, &items).to_pixmap(&mut text);
        assert_eq!((pm.width(), pm.height()), (800, 40));
        // Fundo do painel e do botão Iniciar.
        assert_eq!(pixel(&pm, 400, 5), Some(Color::hex(0x101010)));
        assert_eq!(pixel(&pm, 5, 5), Some(Color::hex(0x101010)));
        // App ativo: fundo mais claro e sublinhado de ponta a ponta.
        assert_eq!(pixel(&pm, 50, 3), Some(Color::hex(0x333333)));
        assert_eq!(pixel(&pm, 49, 39), Some(Color::hex(0x0078D7)));
        // App aberto com o mouse em cima: fundo de hover, sublinhado recuado.
        assert_eq!(pixel(&pm, 98, 3), Some(Color::hex(0x2B2B2B)));
        assert_eq!(pixel(&pm, 97, 39), Some(Color::hex(0x2B2B2B)));
        assert_eq!(pixel(&pm, 120, 39), Some(Color::hex(0x0078D7)));
        // Janela pedindo atenção: o botão inteiro laranja, também embaixo.
        assert_eq!(pixel(&pm, 146, 3), Some(Color::hex(0xCA5010)));
        assert_eq!(pixel(&pm, 146, 39), Some(Color::hex(0xCA5010)));
        // Separador da faixa de mostrar a área de trabalho.
        assert_eq!(pixel(&pm, 795, 20), Some(Color::hex(0x5A5A5A)));
    }
}

/// O controle de volume que abre acima do painel (Windows 10): botão de mudo à
/// esquerda, trilho no meio e o número à direita. Medidas em pontos lógicos.
pub mod action_center;
pub mod battery;
pub mod network;
pub mod toast;
pub mod tray_box;

pub mod volume {
    use clover_config::Theme;

    use crate::Color;
    use crate::draw_list::DrawList;
    use crate::indicators::{Indicator, draw_indicator};
    use crate::text::{Style, Text};

    pub const WIDTH: i32 = 360;
    pub const HEIGHT: i32 = 64;
    /// Botão de mudo `[x, y, w, h]`.
    pub const MUTE: [i32; 4] = [8, 8, 48, 48];
    /// Começo e fim do trilho (x), na altura do meio.
    pub const TRACK: (i32, i32) = (72, 300);

    pub fn render(
        text: &mut Text,
        theme: &Theme,
        scale: f64,
        percent: u8,
        muted: bool,
        mute_hover: bool,
    ) -> DrawList {
        let px = |v: i32| (v as f64 * scale).round() as i32;
        let mut list = DrawList::new(px(WIDTH) as u32, px(HEIGHT) as u32);
        let c = &theme.colors;
        list.rect(0, 0, px(WIDTH), px(HEIGHT), c.menu);
        list.stroke(0, 0, px(WIDTH), px(HEIGHT), px(1).max(1), Color::hex(0x474747));
        let [mx, my, mw, mh] = MUTE.map(px);
        if mute_hover {
            list.rect(mx, my, mw, mh, c.menu_hover);
        }
        let speaker = Indicator::Volume { percent, muted };
        list.shape(mx, my, mw, mh, |pm| {
            draw_indicator(pm, speaker, mw as f32 / 2.0, mh as f32 / 2.0, scale as f32)
        });
        // Trilho: parte cheia azul até o volume, o resto cinza; o pegador branco.
        let (x0, x1) = (px(TRACK.0), px(TRACK.1));
        let mid = px(HEIGHT / 2);
        let filled = x0 + ((x1 - x0) as f32 * percent.min(100) as f32 / 100.0) as i32;
        list.rect(x0, mid - px(1), x1 - x0, px(2).max(1), c.control_border);
        list.rect(x0, mid - px(1), filled - x0, px(2).max(1), c.accent);
        list.rect(filled - px(4), mid - px(12), px(8), px(24), c.menu_text);
        let style = Style {
            family: &theme.font,
            size: (18.0 * scale) as f32,
            color: c.menu_text,
        };
        let (_, th) = text.measure("0", &style);
        list.text(
            px(TRACK.1 + 16),
            mid - (th / 2.0) as i32,
            &percent.to_string(),
            &style,
            None,
        );
        list
    }
}
