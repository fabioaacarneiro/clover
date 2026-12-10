//! Desenho do painel de rede do Windows 10 (o clique no ícone de rede do painel):
//! a lista das redes Wi-Fi, a rede aberta com o botão "Connect"/"Disconnect" ou o
//! campo da senha, o link "Network & Internet settings" e os botões rápidos Wi-Fi e
//! Airplane mode embaixo.
//!
//! As posições saem de `layout`, uma função pura (testada): o compositor usa a mesma
//! para saber o que está embaixo do mouse (`hit_at`).

use clover_config::Theme;

use crate::Color;
use crate::draw_list::DrawList;
use crate::indicators::{Indicator, draw_indicator, wifi_bars};
use crate::text::{Style, Text};

pub const WIDTH: i32 = 360;
/// Altura de uma rede na lista (fechada).
pub const ROW_H: i32 = 60;
/// No máximo tantas redes na lista (as mais fortes; a em uso vem antes).
pub const MAX_ROWS: usize = 8;
/// Altura da frase no lugar da lista ("Searching for networks...").
const MESSAGE_H: i32 = 60;
/// Altura da área do link para as Configurações.
const LINK_H: i32 = 52;
/// Altura da fileira de botões rápidos.
const QUICK_H: i32 = 84;
/// Tamanho de um botão rápido.
pub const TILE: (i32, i32) = (104, 68);
/// Margem dos lados.
const PAD: i32 = 12;
/// Botões da rede aberta (Connect, Next, Cancel).
const BUTTON: (i32, i32) = (120, 32);

const BORDER: Color = Color::hex(0x474747);

/// Uma rede como o desenho precisa.
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub name: String,
    /// Força do sinal, 0–100.
    pub signal: u8,
    pub secured: bool,
    pub connected: bool,
}

/// O que ocupa o lugar da lista.
#[derive(Clone, Debug, PartialEq)]
pub enum List {
    /// A leitura das redes ainda não terminou.
    Searching,
    WifiOff,
    /// Sem `nmcli` (NetworkManager): só a frase e o link.
    Unavailable,
    Networks(Vec<Row>),
}

/// O que aparece embaixo da rede aberta.
#[derive(Clone, Debug, PartialEq)]
pub enum Detail {
    /// O botão "Connect" (ou "Disconnect", na rede em uso).
    Button,
    /// O campo da senha: quantos caracteres digitados e se a última tentativa falhou.
    Password { length: usize, error: bool },
    /// Conectando em segundo plano.
    Connecting,
}

/// As partes que respondem ao clique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    /// A linha de uma rede (abre ou fecha a rede).
    Row(usize),
    /// "Connect" ou "Disconnect" na rede aberta.
    RowButton,
    Field,
    Next,
    Cancel,
    Settings,
    Wifi,
    Airplane,
}

/// Tudo o que o desenho precisa saber.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    pub list: List,
    /// A rede aberta (índice em `List::Networks`) e o que aparece embaixo dela.
    pub expanded: Option<(usize, Detail)>,
    pub wifi_on: bool,
    pub airplane: bool,
    pub hover: Option<Hit>,
}

/// Um retângulo `[x, y, largura, altura]` em pontos, a partir do canto do painel.
pub type Rect = [i32; 4];

/// Onde fica cada parte.
#[derive(Debug, PartialEq)]
pub struct Layout {
    /// A linha de cada rede (só a parte de cima, de `ROW_H`).
    pub rows: Vec<Rect>,
    /// A área toda da rede aberta, com a parte de baixo (fundo mais claro).
    pub expanded_area: Option<Rect>,
    pub row_button: Option<Rect>,
    pub field: Option<Rect>,
    pub next: Option<Rect>,
    pub cancel: Option<Rect>,
    /// A frase no lugar da lista, quando não há lista.
    pub message: Option<Rect>,
    pub settings: Rect,
    pub wifi: Option<Rect>,
    pub airplane: Option<Rect>,
    pub height: i32,
}

/// Quanto a rede aberta cresce embaixo da linha, para cada `Detail`.
fn detail_height(detail: &Detail) -> i32 {
    match detail {
        Detail::Button => BUTTON.1 + PAD,
        // Frase, campo, aviso de erro e os dois botões.
        Detail::Password { .. } => 128,
        Detail::Connecting => 32,
    }
}

/// Calcula onde fica cada parte do painel.
pub fn layout(view: &View) -> Layout {
    let mut out = Layout {
        rows: Vec::new(),
        expanded_area: None,
        row_button: None,
        field: None,
        next: None,
        cancel: None,
        message: None,
        settings: [0, 0, 0, 0],
        wifi: None,
        airplane: None,
        height: 0,
    };
    let mut y = 0;
    match &view.list {
        List::Networks(rows) => {
            for i in 0..rows.len().min(MAX_ROWS) {
                out.rows.push([0, y, WIDTH, ROW_H]);
                let open = view.expanded.as_ref().filter(|(index, _)| *index == i);
                if let Some((_, detail)) = open {
                    let extra = detail_height(detail);
                    out.expanded_area = Some([0, y, WIDTH, ROW_H + extra]);
                    place_detail(&mut out, detail, y + ROW_H);
                    y += extra;
                }
                y += ROW_H;
            }
        }
        _ => {
            out.message = Some([0, y, WIDTH, MESSAGE_H]);
            y += MESSAGE_H;
        }
    }
    out.settings = [PAD - 4, y + 6, WIDTH - 2 * PAD + 8, 24];
    y += LINK_H;
    if view.list != List::Unavailable {
        let (tw, th) = TILE;
        out.wifi = Some([PAD, y + 8, tw, th]);
        out.airplane = Some([PAD + tw + 4, y + 8, tw, th]);
        y += QUICK_H;
    }
    out.height = y;
    out
}

/// Posições das partes de baixo da rede aberta (`top` = logo abaixo da linha).
fn place_detail(out: &mut Layout, detail: &Detail, top: i32) {
    let (bw, bh) = BUTTON;
    match detail {
        Detail::Button => out.row_button = Some([WIDTH - PAD - bw, top, bw, bh]),
        Detail::Password { .. } => {
            out.field = Some([56, top + 22, WIDTH - 56 - PAD, 32]);
            out.next = Some([WIDTH - PAD - 2 * bw - 8, top + 84, bw, bh]);
            out.cancel = Some([WIDTH - PAD - bw, top + 84, bw, bh]);
        }
        Detail::Connecting => {}
    }
}

fn inside(rect: Rect, x: i32, y: i32) -> bool {
    let [rx, ry, rw, rh] = rect;
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

/// A parte em `(x, y)` (pontos, a partir do canto do painel).
pub fn hit_at(layout: &Layout, x: i32, y: i32) -> Option<Hit> {
    // Os botões primeiro: ficam dentro da área da rede aberta.
    let buttons = [
        (layout.row_button, Hit::RowButton),
        (layout.field, Hit::Field),
        (layout.next, Hit::Next),
        (layout.cancel, Hit::Cancel),
        (Some(layout.settings), Hit::Settings),
        (layout.wifi, Hit::Wifi),
        (layout.airplane, Hit::Airplane),
    ];
    for (rect, hit) in buttons {
        if rect.is_some_and(|r| inside(r, x, y)) {
            return Some(hit);
        }
    }
    layout.rows.iter().position(|r| inside(*r, x, y)).map(Hit::Row)
}

/// A frase de baixo de uma rede ("Connected, secured", "Secured", "Open").
pub fn row_subtitle(row: &Row) -> &'static str {
    match (row.connected, row.secured) {
        (true, true) => "Connected, secured",
        (true, false) => "Connected",
        (false, true) => "Secured",
        (false, false) => "Open",
    }
}

/// Desenha o painel inteiro.
pub fn render(text: &mut Text, theme: &Theme, scale: f64, view: &View) -> DrawList {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let at = |r: Rect| r.map(px);
    let shape = layout(view);
    let c = &theme.colors;
    let (w, h) = (px(WIDTH), px(shape.height));
    let mut list = DrawList::new(w.max(1) as u32, h.max(1) as u32);
    list.rect(0, 0, w, h, c.menu);
    let style = |size: f32, color: Color| Style {
        family: &theme.font,
        size: size * scale as f32,
        color,
    };

    if let Some(area) = shape.expanded_area {
        let [x, y, aw, ah] = at(area);
        list.rect(x, y, aw, ah, c.menu_hover);
    }
    if let List::Networks(rows) = &view.list {
        for (i, (row, rect)) in rows.iter().zip(&shape.rows).enumerate() {
            let [x, y, rw, rh] = at(*rect);
            let open = view.expanded.as_ref().is_some_and(|(e, _)| *e == i);
            if view.hover == Some(Hit::Row(i)) && !open {
                list.rect(x, y, rw, rh, c.menu_hover);
            }
            let bars = wifi_bars(row.signal);
            list.shape(x + px(PAD), y + px(14), px(32), px(32), |pm| {
                draw_indicator(
                    pm,
                    Indicator::Wifi { bars },
                    16.0 * scale as f32,
                    16.0 * scale as f32,
                    scale as f32,
                )
            });
            let name_w = Some(px(WIDTH - 56 - PAD) as f32);
            list.text(
                x + px(56),
                y + px(10),
                &row.name,
                &style(15.0, c.menu_text),
                name_w,
            );
            list.text(
                x + px(56),
                y + px(32),
                row_subtitle(row),
                &style(12.0, c.text_dim),
                name_w,
            );
        }
    }
    if let Some((_, detail)) = &view.expanded {
        render_detail(&mut list, text, theme, scale, view, &shape, detail);
    }
    if let Some(rect) = shape.message {
        let message = match view.list {
            List::Searching => "Searching for networks...",
            List::WifiOff => "Wi-Fi is turned off",
            _ => "Network information is not available",
        };
        let [x, y, ..] = at(rect);
        list.text(x + px(PAD), y + px(20), message, &style(14.0, c.menu_text), None);
    }

    let [sx, sy, sw, sh] = at(shape.settings);
    if view.hover == Some(Hit::Settings) {
        list.rect(sx, sy, sw, sh, c.menu_hover);
    }
    list.text(
        sx + px(4),
        sy + px(3),
        "Network & Internet settings",
        &style(14.0, c.accent),
        None,
    );
    list.text(
        sx + px(4),
        sy + px(24),
        "Change settings, such as making a connection metered.",
        &style(11.0, c.text_dim),
        Some(px(WIDTH - 2 * PAD) as f32),
    );

    if let Some(rect) = shape.wifi {
        let on = view.wifi_on && !view.airplane;
        let icon = Indicator::Wifi { bars: 4 };
        let tile = Tile {
            icon,
            label: "Wi-Fi",
            on,
            hover: view.hover == Some(Hit::Wifi),
        };
        quick_tile(&mut list, theme, scale, rect, &tile);
    }
    if let Some(rect) = shape.airplane {
        let tile = Tile {
            icon: Indicator::Airplane,
            label: "Airplane mode",
            on: view.airplane,
            hover: view.hover == Some(Hit::Airplane),
        };
        quick_tile(&mut list, theme, scale, rect, &tile);
    }
    list.stroke(0, 0, w, h, px(1).max(1), BORDER);
    list
}

/// A parte de baixo da rede aberta: o botão, o campo da senha ou "Connecting...".
fn render_detail(
    list: &mut DrawList,
    text: &mut Text,
    theme: &Theme,
    scale: f64,
    view: &View,
    shape: &Layout,
    detail: &Detail,
) {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let c = &theme.colors;
    let style = |size: f32, color: Color| Style {
        family: &theme.font,
        size: size * scale as f32,
        color,
    };
    let connected = match (&view.list, &view.expanded) {
        (List::Networks(rows), Some((i, _))) => rows.get(*i).is_some_and(|r| r.connected),
        _ => false,
    };
    let Some([_, area_y, ..]) = shape.expanded_area else {
        return;
    };
    let below = area_y + ROW_H;
    match detail {
        Detail::Button => {
            let label = if connected { "Disconnect" } else { "Connect" };
            if let Some(rect) = shape.row_button {
                button(
                    list,
                    text,
                    theme,
                    scale,
                    rect,
                    label,
                    view.hover == Some(Hit::RowButton),
                );
            }
        }
        Detail::Connecting => {
            list.text(
                px(56),
                px(below + 4),
                "Connecting...",
                &style(13.0, c.menu_text),
                None,
            );
        }
        Detail::Password { length, error } => {
            list.text(
                px(56),
                px(below),
                "Enter the network security key",
                &style(12.0, c.menu_text),
                None,
            );
            if let Some(rect) = shape.field {
                let [x, y, fw, fh] = rect.map(px);
                list.rect(x, y, fw, fh, c.window);
                list.stroke(x, y, fw, fh, px(1).max(1), c.accent);
                // A senha nunca aparece: um ponto por caractere e o cursor depois.
                let dots = "\u{2022}".repeat(*length);
                let dot_style = style(14.0, c.window_text);
                let (dots_w, _) = text.measure(&dots, &dot_style);
                list.text(
                    x + px(8),
                    y + px(7),
                    &dots,
                    &dot_style,
                    Some((fw - px(16)) as f32),
                );
                let caret_x = x + px(8) + (dots_w as i32).min(fw - px(16));
                list.rect(caret_x, y + px(7), px(1).max(1), px(18), c.window_text);
            }
            if *error {
                let red = Color::hex(0xFF99A4);
                list.text(
                    px(56),
                    px(below + 60),
                    "Can't connect to this network",
                    &style(12.0, red),
                    None,
                );
            }
            if let Some(rect) = shape.next {
                button(
                    list,
                    text,
                    theme,
                    scale,
                    rect,
                    "Next",
                    view.hover == Some(Hit::Next),
                );
            }
            if let Some(rect) = shape.cancel {
                button(
                    list,
                    text,
                    theme,
                    scale,
                    rect,
                    "Cancel",
                    view.hover == Some(Hit::Cancel),
                );
            }
        }
    }
}

/// Um botão cinza com o texto no meio.
fn button(
    list: &mut DrawList,
    text: &mut Text,
    theme: &Theme,
    scale: f64,
    rect: Rect,
    label: &str,
    hover: bool,
) {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let c = &theme.colors;
    let [x, y, w, h] = rect.map(px);
    list.rect(x, y, w, h, if hover { c.control_hover } else { c.control });
    let style = Style {
        family: &theme.font,
        size: 13.0 * scale as f32,
        color: c.menu_text,
    };
    let (tw, th) = text.measure(label, &style);
    list.text(
        x + (w - tw as i32) / 2,
        y + (h - th as i32) / 2,
        label,
        &style,
        None,
    );
}

/// Um botão rápido (aqui e na Central de Ações).
#[derive(Clone, Copy)]
pub struct Tile<'a> {
    pub icon: Indicator,
    pub label: &'a str,
    /// Ligado: fundo na cor de destaque.
    pub on: bool,
    pub hover: bool,
}

/// Um botão rápido: quadrado com o ícone em cima e o nome embaixo.
pub fn quick_tile(list: &mut DrawList, theme: &Theme, scale: f64, rect: Rect, tile: &Tile) {
    let Tile {
        icon,
        label,
        on,
        hover,
    } = *tile;
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let c = &theme.colors;
    let [x, y, w, h] = rect.map(px);
    let background = match (on, hover) {
        (true, _) => c.accent,
        (false, true) => c.control_hover,
        (false, false) => c.control,
    };
    list.rect(x, y, w, h, background);
    let s = scale as f32;
    list.shape(x + px(6), y + px(6), px(24), px(24), |pm| {
        draw_indicator(pm, icon, 12.0 * s, 12.0 * s, s)
    });
    // Letra pequena: "Airplane mode" cabe no botão de 88 da Central de Ações.
    let style = Style {
        family: &theme.font,
        size: 11.0 * scale as f32,
        color: c.menu_text,
    };
    list.text(x + px(6), y + h - px(22), label, &style, Some((w - px(8)) as f32));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(name: &str, connected: bool) -> Row {
        Row {
            name: name.to_string(),
            signal: 80,
            secured: true,
            connected,
        }
    }

    fn view(list: List, expanded: Option<(usize, Detail)>) -> View {
        View {
            list,
            expanded,
            wifi_on: true,
            airplane: false,
            hover: None,
        }
    }

    #[test]
    fn rows_are_stacked_and_the_open_one_grows() {
        let rows = vec![
            network("Home", true),
            network("Cafe", false),
            network("Office", false),
        ];
        let closed = layout(&view(List::Networks(rows.clone()), None));
        assert_eq!(closed.rows[1], [0, ROW_H, WIDTH, ROW_H]);
        assert_eq!(closed.height, 3 * ROW_H + LINK_H + QUICK_H);

        let open = layout(&view(List::Networks(rows), Some((0, Detail::Button))));
        // A segunda rede desce o tanto que a primeira cresceu.
        assert_eq!(open.rows[1][1], ROW_H + BUTTON.1 + PAD);
        let button = open.row_button.unwrap();
        assert_eq!(button[1], ROW_H);
        assert_eq!(hit_at(&open, button[0] + 5, button[1] + 5), Some(Hit::RowButton));
        assert_eq!(hit_at(&open, 5, open.rows[2][1] + 5), Some(Hit::Row(2)));
    }

    #[test]
    fn password_parts_and_quick_buttons() {
        let detail = Detail::Password {
            length: 3,
            error: false,
        };
        let shape = layout(&view(
            List::Networks(vec![network("Office", false)]),
            Some((0, detail)),
        ));
        let field = shape.field.unwrap();
        assert_eq!(hit_at(&shape, field[0] + 1, field[1] + 1), Some(Hit::Field));
        let next = shape.next.unwrap();
        let cancel = shape.cancel.unwrap();
        assert!(next[0] + next[2] < cancel[0], "Next à esquerda de Cancel");
        let wifi = shape.wifi.unwrap();
        let airplane = shape.airplane.unwrap();
        assert_eq!(wifi[1], airplane[1]);
        assert_eq!(
            hit_at(&shape, airplane[0] + 2, airplane[1] + 2),
            Some(Hit::Airplane)
        );
        assert_eq!(shape.height, airplane[1] + QUICK_H - 8);
    }

    #[test]
    fn message_instead_of_the_list() {
        let searching = layout(&view(List::Searching, None));
        assert!(searching.message.is_some() && searching.rows.is_empty());
        assert!(searching.wifi.is_some());
        // Sem NetworkManager: sem botões rápidos.
        let unavailable = layout(&view(List::Unavailable, None));
        assert!(unavailable.wifi.is_none() && unavailable.airplane.is_none());
        assert_eq!(unavailable.height, MESSAGE_H + LINK_H);
    }

    #[test]
    fn subtitles() {
        assert_eq!(row_subtitle(&network("a", true)), "Connected, secured");
        assert_eq!(row_subtitle(&network("a", false)), "Secured");
    }

    #[test]
    fn the_button_that_is_on_uses_the_accent_color() {
        let theme = Theme::default();
        let mut text = Text::new();
        let mut v = view(List::WifiOff, None);
        v.wifi_on = false;
        v.airplane = true;
        let shape = layout(&v);
        let pm = render(&mut text, &theme, 1.0, &v).to_pixmap(&mut text);
        let [ax, ay, ..] = shape.airplane.unwrap();
        let [wx, wy, ..] = shape.wifi.unwrap();
        // Um ponto perto do canto de baixo à direita, longe do ícone e do texto.
        let corner = |x: i32, y: i32| crate::pixel(&pm, (x + TILE.0 - 3) as u32, (y + TILE.1 - 3) as u32);
        assert_eq!(corner(ax, ay), Some(theme.colors.accent));
        assert_eq!(corner(wx, wy), Some(theme.colors.control));
    }
}
