//! Desenho do painel (a barra de tarefas do Windows 10, sem transparência):
//! botão Iniciar, botões dos apps só com o ícone, relógio e a faixa de "mostrar a
//! área de trabalho". Quem decide onde cada item fica é o compositor; aqui só se
//! desenha cada item no retângulo dado.

use olwm_config::Theme;
use tiny_skia::{Paint, PathBuilder, Pixmap, PixmapPaint, Stroke, Transform};

use crate::text::{Style, Text};
use crate::{Color, fill_rect, sk};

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
) -> Pixmap {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let (w, h) = (px(width).max(1), px(height).max(1));
    let mut pm = Pixmap::new(w as u32, h as u32).expect("painel com tamanho válido");
    let c = &theme.colors;
    fill_rect(&mut pm, 0, 0, w, h, c.panel);
    for item in items {
        let (x0, x1) = (px(item.x), px(item.x + item.w));
        let area = [x0, 0, x1 - x0, h];
        match &item.view {
            ItemView::Start { hover } => draw_start(&mut pm, area, *hover, scale, theme),
            ItemView::Task {
                icon,
                title,
                active,
                hover,
            } => draw_task(
                &mut pm,
                text,
                area,
                (*icon, title),
                (*active, *hover),
                scale,
                theme,
            ),
            ItemView::Clock { time, date, hover } => {
                draw_clock(&mut pm, text, area, (time, date), *hover, scale, theme)
            }
            ItemView::TrayIcon { icon, title, hover } => {
                draw_tray_icon(&mut pm, text, area, (*icon, title), *hover, scale, theme)
            }
            ItemView::Indicator { indicator, hover } => {
                if *hover {
                    fill_rect(&mut pm, x0, 0, x1 - x0, h, c.panel_hover);
                }
                let (cx, cy) = ((x0 + x1) as f32 / 2.0, h as f32 / 2.0);
                crate::indicators::draw_indicator(&mut pm, *indicator, cx, cy, scale as f32);
            }
            ItemView::ShowDesktop { hover } => {
                if *hover {
                    fill_rect(&mut pm, x0, 0, x1 - x0, h, c.panel_hover);
                }
                // Linha fina à esquerda separa a faixa do relógio.
                fill_rect(&mut pm, x0, 0, px(1).max(1), h, Color::hex(0x5A5A5A));
            }
        }
    }
    pm
}

/// Botão Iniciar: um anel branco (símbolo do olwm; o logotipo do Windows é marca
/// registrada — decisão D8).
fn draw_start(pm: &mut Pixmap, area: [i32; 4], hover: bool, scale: f64, theme: &Theme) {
    let [x, y, w, h] = area;
    if hover {
        fill_rect(pm, x, y, w, h, theme.colors.panel_hover);
    }
    let radius = (7.0 * scale) as f32;
    let (cx, cy) = (x as f32 + w as f32 / 2.0, y as f32 + h as f32 / 2.0);
    let Some(circle) = PathBuilder::from_circle(cx, cy, radius) else {
        return;
    };
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(sk(theme.colors.panel_text));
    let stroke = Stroke {
        width: (2.0 * scale) as f32,
        ..Stroke::default()
    };
    pm.stroke_path(&circle, &paint, &stroke, Transform::identity(), None);
}

/// Botão de um app: só o ícone; sublinhado na cor de destaque (app aberto) e fundo
/// mais claro quando é a janela em foco.
/// Tamanho do ícone da bandeja (pontos lógicos), como os do Windows 10.
pub const TRAY_ICON: i32 = 16;

/// Um ícone da bandeja: a imagem de 16 pontos no meio; sem ela, a inicial do título.
fn draw_tray_icon(
    pm: &mut Pixmap,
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
        fill_rect(pm, x, y, w, h, c.panel_hover);
    }
    let size = (TRAY_ICON as f64 * scale).round() as i32;
    let (ix, iy) = (x + (w - size) / 2, y + (h - size) / 2);
    if let Some(image) = icon {
        // A imagem pode ter outra proporção: centraliza pelo tamanho real dela.
        let (iw, ih) = (image.width() as i32, image.height() as i32);
        let (cx, cy) = (x + (w - iw) / 2, y + (h - ih) / 2);
        pm.draw_pixmap(
            cx,
            cy,
            image.as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
        return;
    }
    let letter: String = title.chars().next().unwrap_or('?').to_uppercase().collect();
    let style = Style {
        family: &theme.font,
        size: (11.0 * scale) as f32,
        color: c.panel_text,
    };
    fill_rect(pm, ix, iy, size, size, c.accent);
    let (lw, lh) = text.measure(&letter, &style);
    text.draw(
        pm,
        &letter,
        ix + ((size as f32 - lw) / 2.0) as i32,
        iy + ((size as f32 - lh) / 2.0) as i32,
        None,
        &style,
    );
}

fn draw_task(
    pm: &mut Pixmap,
    text: &mut Text,
    area: [i32; 4],
    (icon, title): (Option<&Pixmap>, &str),
    (active, hover): (bool, bool),
    scale: f64,
    theme: &Theme,
) {
    let [x, y, w, h] = area;
    let c = &theme.colors;
    if active {
        fill_rect(pm, x, y, w, h, Color::hex(0x333333));
    } else if hover {
        fill_rect(pm, x, y, w, h, c.panel_hover);
    }
    let line = (2.0 * scale).round().max(1.0) as i32;
    let inset = if active { 0 } else { (4.0 * scale) as i32 };
    fill_rect(pm, x + inset, y + h - line, w - 2 * inset, line, c.accent);

    let size = (TASK_ICON as f64 * scale).round() as i32;
    let (ix, iy) = (x + (w - size) / 2, y + (h - size) / 2);
    match icon {
        Some(image) => {
            pm.draw_pixmap(
                ix,
                iy,
                image.as_ref(),
                &PixmapPaint::default(),
                Transform::identity(),
                None,
            );
        }
        None => {
            // Sem ícone: um quadrado com a primeira letra do título.
            fill_rect(pm, ix, iy, size, size, c.accent);
            let letter: String = title.chars().next().unwrap_or('?').to_uppercase().collect();
            let style = Style {
                family: &theme.font,
                size: (14.0 * scale) as f32,
                color: c.panel_text,
            };
            let (lw, lh) = text.measure(&letter, &style);
            let lx = ix + ((size as f32 - lw) / 2.0) as i32;
            let ly = iy + ((size as f32 - lh) / 2.0) as i32;
            text.draw(pm, &letter, lx, ly, None, &style);
        }
    }
}

/// Relógio em duas linhas (hora em cima, data embaixo), centralizado.
fn draw_clock(
    pm: &mut Pixmap,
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
        fill_rect(pm, x, y, w, h, c.panel_hover);
    }
    let style = Style {
        family: &theme.font,
        size: (theme.font_size as f64 * scale) as f32,
        color: c.panel_text,
    };
    let (tw, th) = text.measure(time, &style);
    let (dw, _) = text.measure(date, &style);
    let top = y + (h - 2 * th as i32) / 2;
    text.draw(
        pm,
        time,
        x + ((w as f32 - tw) / 2.0) as i32,
        top,
        Some(w as f32),
        &style,
    );
    text.draw(
        pm,
        date,
        x + ((w as f32 - dw) / 2.0) as i32,
        top + th as i32,
        Some(w as f32),
        &style,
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
                },
            },
            Placed {
                x: 795,
                w: 5,
                view: ItemView::ShowDesktop { hover: false },
            },
        ];
        let pm = render_panel(&mut text, &theme, 800, 40, 1.0, &items);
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
        // Separador da faixa de mostrar a área de trabalho.
        assert_eq!(pixel(&pm, 795, 20), Some(Color::hex(0x5A5A5A)));
    }
}

/// O controle de volume que abre acima do painel (Windows 10): botão de mudo à
/// esquerda, trilho no meio e o número à direita. Medidas em pontos lógicos.
pub mod volume {
    use olwm_config::Theme;
    use tiny_skia::Pixmap;

    use crate::indicators::{Indicator, draw_indicator};
    use crate::text::{Style, Text};
    use crate::{Color, fill_rect, stroke_rect};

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
    ) -> Pixmap {
        let px = |v: i32| (v as f64 * scale).round() as i32;
        let mut pm = Pixmap::new(px(WIDTH) as u32, px(HEIGHT) as u32).expect("controle com tamanho válido");
        let c = &theme.colors;
        fill_rect(&mut pm, 0, 0, px(WIDTH), px(HEIGHT), c.menu);
        stroke_rect(
            &mut pm,
            0,
            0,
            px(WIDTH),
            px(HEIGHT),
            px(1).max(1),
            Color::hex(0x474747),
        );
        let [mx, my, mw, mh] = MUTE.map(px);
        if mute_hover {
            fill_rect(&mut pm, mx, my, mw, mh, c.menu_hover);
        }
        let speaker = Indicator::Volume { percent, muted };
        draw_indicator(
            &mut pm,
            speaker,
            (mx + mw / 2) as f32,
            (my + mh / 2) as f32,
            scale as f32,
        );
        // Trilho: parte cheia azul até o volume, o resto cinza; o pegador branco.
        let (x0, x1) = (px(TRACK.0), px(TRACK.1));
        let mid = px(HEIGHT / 2);
        let filled = x0 + ((x1 - x0) as f32 * percent.min(100) as f32 / 100.0) as i32;
        fill_rect(&mut pm, x0, mid - px(1), x1 - x0, px(2).max(1), c.control_border);
        fill_rect(&mut pm, x0, mid - px(1), filled - x0, px(2).max(1), c.accent);
        fill_rect(&mut pm, filled - px(4), mid - px(12), px(8), px(24), c.menu_text);
        let style = Style {
            family: &theme.font,
            size: (18.0 * scale) as f32,
            color: c.menu_text,
        };
        let (_, th) = text.measure("0", &style);
        text.draw(
            &mut pm,
            &percent.to_string(),
            px(TRACK.1 + 16),
            mid - (th / 2.0) as i32,
            None,
            &style,
        );
        pm
    }
}
