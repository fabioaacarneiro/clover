//! Desenho da Central de Ações do Windows 10 (o ícone de notificações do painel): um
//! painel alto no lado direito com o link "Manage notifications", as notificações
//! agrupadas por app (rolam com a rodinha), "Clear all notifications" e a grade de
//! botões rápidos embaixo.
//!
//! As posições saem de `layout`, pura e testada: o compositor usa a mesma para saber
//! o que está embaixo do mouse (`hit_at`).

use clover_config::Theme;

use crate::Color;
use crate::draw_list::DrawList;
use crate::panel::network::{Tile, quick_tile};
use crate::panel::toast::{Card, CardHit, card_hit, card_layout, render_card};
use crate::text::{Style, Text, bold};

pub const WIDTH: i32 = 396;
/// Altura do alto, com o link "Manage notifications".
const TOP_H: i32 = 48;
/// Altura do nome de um grupo (o app).
const GROUP_H: i32 = 36;
/// A parte de baixo: "Clear all", duas fileiras de botões e a nota do Focus assist.
const BOTTOM_H: i32 = 192;
/// Os botões rápidos: 4 colunas.
pub const TILE: (i32, i32) = (88, 58);
const TILE_GAP: i32 = 4;
const SIDE: i32 = 16;
/// Os cartões da Central são mais estreitos que o painel (margem dos lados).
pub const CARD_W: i32 = WIDTH - 2 * SIDE;

/// Um retângulo `[x, y, largura, altura]` a partir do canto do painel.
pub type Rect = [i32; 4];

/// Uma linha da lista: o nome de um grupo ou o cartão de uma notificação.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    Group(String),
    /// O índice da notificação na lista dada.
    Card(usize),
}

/// As linhas da lista: `apps` é o app de cada notificação, a mais nova primeiro. Os
/// grupos saem na ordem da notificação mais nova de cada app.
pub fn entries(apps: &[&str]) -> Vec<Entry> {
    let mut groups: Vec<&str> = Vec::new();
    for app in apps {
        if !groups.contains(app) {
            groups.push(app);
        }
    }
    let mut out = Vec::new();
    for group in groups {
        out.push(Entry::Group(group.to_string()));
        for (i, app) in apps.iter().enumerate() {
            if *app == group {
                out.push(Entry::Card(i));
            }
        }
    }
    out
}

/// As partes que respondem ao clique.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hit {
    Manage,
    Clear,
    Tile(usize),
    Card(usize, CardHit),
}

/// Onde fica cada parte.
#[derive(Debug, PartialEq)]
pub struct Layout {
    pub manage: Rect,
    /// As linhas visíveis (já com a rolagem), com o retângulo de cada uma.
    pub rows: Vec<(Entry, Rect)>,
    /// A área da lista (o que passa dela não aparece).
    pub list: Rect,
    /// A altura de tudo na lista (para limitar a rolagem).
    pub content_h: i32,
    pub clear: Option<Rect>,
    pub tiles: Vec<Rect>,
    /// Onde vai a nota "Focus assist: Set in config.lua".
    pub note_y: i32,
}

/// Calcula as partes para um painel de `height` de altura. `card_heights`: a altura
/// de cada cartão (pela notificação); `tiles`: quantos botões rápidos.
pub fn layout(height: i32, entries: &[Entry], card_heights: &[i32], scroll: i32, tiles: usize) -> Layout {
    let list_top = TOP_H;
    let list_bottom = height - BOTTOM_H;
    let list = [0, list_top, WIDTH, (list_bottom - list_top).max(0)];
    let mut rows = Vec::new();
    let mut y = list_top - scroll;
    for entry in entries {
        let h = match entry {
            Entry::Group(_) => GROUP_H,
            Entry::Card(i) => card_heights.get(*i).copied().unwrap_or(0) + 4,
        };
        let visible = y + h > list_top && y < list_bottom;
        if visible {
            let x = if matches!(entry, Entry::Group(_)) { 0 } else { SIDE };
            rows.push((entry.clone(), [x, y, WIDTH - 2 * x, h]));
        }
        y += h;
    }
    let content_h = y + scroll - list_top;
    let bottom = height - BOTTOM_H;
    let clear = (!entries.is_empty()).then_some([WIDTH - SIDE - 180, bottom + 6, 180, 24]);
    let (tw, th) = TILE;
    let tiles_top = bottom + 36;
    let mut tile_rects = Vec::new();
    for i in 0..tiles as i32 {
        let (column, row) = (i % 4, i / 4);
        tile_rects.push([
            SIDE + column * (tw + TILE_GAP),
            tiles_top + row * (th + TILE_GAP),
            tw,
            th,
        ]);
    }
    Layout {
        manage: [WIDTH - SIDE - 170, 12, 170, 24],
        rows,
        list,
        content_h,
        clear,
        tiles: tile_rects,
        note_y: tiles_top + 2 * (th + TILE_GAP) + 2,
    }
}

/// A rolagem máxima (a lista inteira cabendo, nada a rolar).
pub fn max_scroll(layout: &Layout) -> i32 {
    (layout.content_h - layout.list[3]).max(0)
}

fn inside(rect: Rect, x: i32, y: i32) -> bool {
    let [rx, ry, rw, rh] = rect;
    x >= rx && x < rx + rw && y >= ry && y < ry + rh
}

/// A parte em `(x, y)`. `card_layouts`: as partes de cada cartão (`card_layout`).
pub fn hit_at(
    layout: &Layout,
    card_layouts: &[crate::panel::toast::CardLayout],
    x: i32,
    y: i32,
) -> Option<Hit> {
    if inside(layout.manage, x, y) {
        return Some(Hit::Manage);
    }
    if layout.clear.is_some_and(|r| inside(r, x, y)) {
        return Some(Hit::Clear);
    }
    if let Some(i) = layout.tiles.iter().position(|r| inside(*r, x, y)) {
        return Some(Hit::Tile(i));
    }
    if !inside(layout.list, x, y) {
        return None;
    }
    for (entry, rect) in &layout.rows {
        let Entry::Card(i) = entry else { continue };
        if !inside(*rect, x, y) {
            continue;
        }
        let card = card_layouts.get(*i)?;
        let part = card_hit(card, CARD_W, x - rect[0], y - rect[1])?;
        return Some(Hit::Card(*i, part));
    }
    None
}

/// Tudo o que o desenho precisa saber.
pub struct View<'a> {
    pub height: i32,
    pub cards: Vec<Card<'a>>,
    pub apps: Vec<&'a str>,
    pub scroll: i32,
    pub tiles: Vec<Tile<'a>>,
    /// O Focus assist foi fixado no `config.lua` (o botão não muda nada).
    pub focus_fixed: bool,
    pub hover: Option<Hit>,
}

/// A altura de cada cartão da Central.
pub fn card_heights(cards: &[Card]) -> Vec<i32> {
    cards
        .iter()
        .map(|card| card_layout(CARD_W, false, !card.body.is_empty(), 0).height)
        .collect()
}

/// Desenha a Central inteira.
pub fn render(text: &mut Text, theme: &Theme, scale: f64, view: &View) -> DrawList {
    let px = |v: i32| (v as f64 * scale).round() as i32;
    let c = &theme.colors;
    let rows = entries(&view.apps);
    let heights = card_heights(&view.cards);
    let shape = layout(view.height, &rows, &heights, view.scroll, view.tiles.len());
    let (w, h) = (px(WIDTH), px(view.height));
    let mut list = DrawList::new(w.max(1) as u32, h.max(1) as u32);
    list.rect(0, 0, w, h, c.menu);
    // Linha fina à esquerda, separando das janelas.
    list.rect(0, 0, px(1).max(1), h, Color::hex(0x474747));
    let style = |size: f32, color: Color| Style {
        family: &theme.font,
        size: size * scale as f32,
        color,
    };

    let [mx, my, mw, mh] = shape.manage.map(px);
    if view.hover == Some(Hit::Manage) {
        list.rect(mx, my, mw, mh, c.menu_hover);
    }
    let link = style(13.0, c.accent);
    let (lw, _) = text.measure("Manage notifications", &link);
    list.text(
        mx + mw - lw as i32 - px(4),
        my + px(3),
        "Manage notifications",
        &link,
        None,
    );

    let [lx, ly, lw, lh] = shape.list.map(px);
    list.clip_start(lx, ly, lw, lh);
    if view.cards.is_empty() {
        let empty = style(14.0, c.text_dim);
        let (tw, _) = text.measure("No new notifications", &empty);
        list.text(
            (w - tw as i32) / 2,
            ly + px(24),
            "No new notifications",
            &empty,
            None,
        );
    }
    for (entry, rect) in &shape.rows {
        let [x, y, ..] = rect.map(px);
        match entry {
            Entry::Group(app) => {
                let title_family = bold(&theme.font);
                let group = Style {
                    family: &title_family,
                    size: 14.0 * scale as f32,
                    color: c.menu_text,
                };
                list.text(
                    x + px(SIDE),
                    y + px(10),
                    app,
                    &group,
                    Some(px(WIDTH - 2 * SIDE) as f32),
                );
            }
            Entry::Card(i) => {
                let Some(card) = view.cards.get(*i) else { continue };
                let hover = match view.hover {
                    Some(Hit::Card(hovered, part)) if hovered == *i => Some(part),
                    _ => None,
                };
                let card = Card {
                    hover,
                    ..card.clone()
                };
                render_card(&mut list, text, theme, scale, (x, y), CARD_W, &card);
            }
        }
    }
    list.clip_end();

    if let Some(rect) = shape.clear {
        let [cx, cy, cw, ch] = rect.map(px);
        if view.hover == Some(Hit::Clear) {
            list.rect(cx, cy, cw, ch, c.menu_hover);
        }
        let (tw, _) = text.measure("Clear all notifications", &link);
        list.text(
            cx + cw - tw as i32 - px(4),
            cy + px(3),
            "Clear all notifications",
            &link,
            None,
        );
    }
    for (i, (tile, rect)) in view.tiles.iter().zip(&shape.tiles).enumerate() {
        let tile = Tile {
            hover: view.hover == Some(Hit::Tile(i)),
            ..*tile
        };
        quick_tile(&mut list, theme, scale, *rect, &tile);
    }
    if view.focus_fixed {
        let note = style(11.0, c.text_dim);
        list.text(
            px(SIDE),
            px(shape.note_y),
            "Focus assist: Set in config.lua",
            &note,
            None,
        );
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn groups_follow_the_newest_notification() {
        // A mais nova primeiro: "Mail", depois "Chat", depois "Mail" de novo.
        let rows = entries(&["Mail", "Chat", "Mail"]);
        assert_eq!(
            rows,
            vec![
                Entry::Group("Mail".into()),
                Entry::Card(0),
                Entry::Card(2),
                Entry::Group("Chat".into()),
                Entry::Card(1),
            ]
        );
    }

    #[test]
    fn list_scroll_and_tiles() {
        let rows = entries(&["Mail", "Chat"]);
        let shape = layout(760, &rows, &[60, 60], 0, 6);
        assert_eq!(shape.rows[0].1, [0, TOP_H, WIDTH, GROUP_H]);
        assert_eq!(shape.rows[1].1[1], TOP_H + GROUP_H);
        assert_eq!(shape.content_h, 2 * GROUP_H + 2 * 64);
        assert_eq!(max_scroll(&shape), 0);
        // Quatro botões na primeira fileira, dois na segunda.
        assert_eq!(shape.tiles[3][1], shape.tiles[0][1]);
        assert_eq!(shape.tiles[4][1], shape.tiles[0][1] + TILE.1 + TILE_GAP);
        assert_eq!(shape.tiles[4][0], shape.tiles[0][0]);
        assert!(shape.clear.is_some());
        // Rolar esconde o primeiro grupo.
        let scrolled = layout(760, &rows, &[60, 60], GROUP_H, 6);
        assert_eq!(scrolled.rows[0].0, Entry::Card(0));
        // Sem notificações: sem "Clear all".
        assert!(layout(760, &[], &[], 0, 6).clear.is_none());
    }

    #[test]
    fn hits() {
        let rows = entries(&["Mail"]);
        let card = card_layout(CARD_W, false, true, 0);
        let shape = layout(760, &rows, &[card.height], 0, 6);
        let [x, y, ..] = shape.rows[1].1;
        let [cx, cy, ..] = card.close;
        let cards = [card];
        assert_eq!(
            hit_at(&shape, &cards, x + cx + 2, y + cy + 2),
            Some(Hit::Card(0, CardHit::Close))
        );
        assert_eq!(
            hit_at(&shape, &cards, x + 20, y + 30),
            Some(Hit::Card(0, CardHit::Body))
        );
        let [tx, ty, ..] = shape.tiles[5];
        assert_eq!(hit_at(&shape, &cards, tx + 1, ty + 1), Some(Hit::Tile(5)));
        let [mx, my, ..] = shape.manage;
        assert_eq!(hit_at(&shape, &cards, mx + 1, my + 1), Some(Hit::Manage));
    }
}
