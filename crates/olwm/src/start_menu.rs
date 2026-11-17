//! O menu Iniciar do Windows 10 (decisão D13: desenhado pelo compositor).
//!
//! Abre com a tecla Windows sozinha ou com o botão Iniciar do painel. Digitar busca
//! um app; setas escolhem; Enter abre; Esc (ou clicar fora) fecha. As medidas e as
//! regras puras ficam em `start_menu_layout.rs`.

use olwm_apps::{DesktopEntry, entry_for_app_id, launch_command, menu_entries};
use olwm_config::PanelPosition;
use olwm_draw::Pixmap;
use olwm_draw::start_menu::{Glyph, MenuItem, Placed, ROW_ICON, TILE_ICON, render_start_menu};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            },
            gles::GlesRenderer,
        },
    },
    input::keyboard::Keysym,
    utils::{Logical, Point, Rectangle, Transform},
};

use crate::render::OlwmElement;
use crate::start_menu_layout::{
    LIST_W, MENU_W, MenuHit, POPUP_W, Popup, PopupItem, ROW_H, Row, SEARCH_H, STRIP_ITEMS, STRIP_W,
    StripItem, TILE, build_rows, first_app_row, hit, max_scroll, strip_item_y, tile_pos,
};
use crate::state::Olwm;

/// O estado do menu enquanto está aberto.
#[derive(Default)]
pub struct StartMenu {
    pub open: bool,
    /// Onde o menu está (pontos lógicos).
    pub area: Rectangle<i32, Logical>,
    /// Os apps do menu (lidos ao abrir) e as linhas da lista.
    apps: Vec<DesktopEntry>,
    rows: Vec<Row>,
    /// Os apps fixados que estão instalados.
    tiles: Vec<DesktopEntry>,
    search: String,
    /// Quanto a lista rolou (pontos).
    scroll: i32,
    /// A linha escolhida pelo teclado (índice em `rows`).
    selected: Option<usize>,
    hover: Option<MenuHit>,
    /// A caixinha aberta (usuário ou energia).
    popup: Option<Popup>,
    /// O desenho atual: (o que mudou, buffer, tamanho em pixels).
    drawn: Option<(String, MemoryRenderBuffer, (i32, i32))>,
}

impl Olwm {
    pub fn toggle_start_menu(&mut self) {
        if self.start_menu.open {
            self.close_start_menu();
        } else {
            self.open_start_menu();
        }
    }

    fn open_start_menu(&mut self) {
        let work = self.work_area_at(self.pointer_location);
        let height = self
            .config
            .start_menu
            .height
            .min(work.size.h)
            .max(SEARCH_H + ROW_H);
        let y = match self.config.panel.position {
            PanelPosition::Top => work.loc.y,
            _ => work.loc.y + work.size.h - height,
        };
        let apps = menu_entries(&self.desktop_entries);
        let mut tiles = Vec::new();
        for id in &self.config.start_menu.pinned {
            if let Some(entry) = entry_for_app_id(&apps, id)
                && !tiles.iter().any(|t: &DesktopEntry| t.id == entry.id)
            {
                tiles.push(entry.clone());
            }
        }
        let rows = build_rows(&apps, "");
        self.start_menu = StartMenu {
            open: true,
            area: Rectangle::new((work.loc.x, y).into(), (MENU_W, height).into()),
            apps,
            rows,
            tiles,
            ..StartMenu::default()
        };
        self.dirty = true;
    }

    pub fn close_start_menu(&mut self) {
        self.start_menu = StartMenu::default();
        self.dirty = true;
    }

    /// O que há sob o mouse no menu.
    fn menu_hit_at(&self, p: Point<f64, Logical>) -> MenuHit {
        let m = &self.start_menu;
        let x = p.x - m.area.loc.x as f64;
        let y = p.y - m.area.loc.y as f64;
        hit(
            x,
            y,
            m.area.size.h,
            m.scroll,
            m.rows.len(),
            m.tiles.len(),
            m.popup,
        )
    }

    /// O mouse está sobre o menu aberto.
    pub fn over_start_menu(&self, p: Point<f64, Logical>) -> bool {
        self.start_menu.open && self.start_menu.area.to_f64().contains(p)
    }

    pub fn start_menu_motion(&mut self, p: Point<f64, Logical>) {
        if !self.start_menu.open {
            return;
        }
        let hover = Some(self.menu_hit_at(p));
        if hover != self.start_menu.hover {
            self.start_menu.hover = hover;
            self.dirty = true;
        }
    }

    /// Clique com o menu aberto. Fora dele, o menu fecha (e o clique não passa).
    pub fn start_menu_click(&mut self, p: Point<f64, Logical>) {
        match self.menu_hit_at(p) {
            MenuHit::Outside => self.close_start_menu(),
            MenuHit::Row(i) => self.launch_row(i),
            MenuHit::Tile(i) => {
                if let Some(app) = self.start_menu.tiles.get(i).cloned() {
                    self.launch_app(&app);
                }
            }
            MenuHit::Strip(item) => self.strip_clicked(item),
            MenuHit::Popup(item) => self.popup_clicked(item),
            MenuHit::Search | MenuHit::Inside => {
                self.start_menu.popup = None;
                self.dirty = true;
            }
        }
    }

    pub fn start_menu_scroll(&mut self, amount: f64) {
        let m = &mut self.start_menu;
        let max = max_scroll(m.rows.len(), m.area.size.h);
        m.scroll = (m.scroll + (amount * 2.0) as i32).clamp(0, max);
        self.dirty = true;
    }

    /// Uma tecla com o menu aberto (todas ficam com o menu).
    pub fn start_menu_key(&mut self, sym: Keysym, character: Option<char>) {
        match sym {
            Keysym::Escape => return self.close_start_menu(),
            Keysym::Return | Keysym::KP_Enter => {
                let row = self
                    .start_menu
                    .selected
                    .or_else(|| first_app_row(&self.start_menu.rows));
                if let Some(row) = row {
                    self.launch_row(row);
                }
                return;
            }
            Keysym::BackSpace => {
                self.start_menu.search.pop();
                self.search_changed();
            }
            Keysym::Down => self.move_selection(true),
            Keysym::Up => self.move_selection(false),
            _ => {
                if let Some(c) = character.filter(|c| !c.is_control()) {
                    self.start_menu.search.push(c);
                    self.search_changed();
                }
            }
        }
        self.dirty = true;
    }

    fn search_changed(&mut self) {
        let m = &mut self.start_menu;
        m.rows = build_rows(&m.apps, &m.search);
        m.scroll = 0;
        m.selected = if m.search.is_empty() {
            None
        } else {
            first_app_row(&m.rows)
        };
        self.dirty = true;
    }

    /// Setas: próxima/anterior linha de app (pulando as letras), rolando se precisar.
    fn move_selection(&mut self, down: bool) {
        let m = &mut self.start_menu;
        let apps: Vec<usize> = m
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| matches!(r, Row::App(_)))
            .map(|(i, _)| i)
            .collect();
        if apps.is_empty() {
            return;
        }
        let current = m.selected.and_then(|s| apps.iter().position(|a| *a == s));
        let next = match (current, down) {
            (None, _) => 0,
            (Some(i), true) => (i + 1).min(apps.len() - 1),
            (Some(i), false) => i.saturating_sub(1),
        };
        let row = apps[next];
        m.selected = Some(row);
        // Mantém a linha escolhida visível.
        let visible_h = m.area.size.h - SEARCH_H;
        let top = row as i32 * ROW_H;
        if top < m.scroll {
            m.scroll = top;
        } else if top + ROW_H > m.scroll + visible_h {
            m.scroll = top + ROW_H - visible_h;
        }
    }

    fn launch_row(&mut self, row: usize) {
        let app = match self.start_menu.rows.get(row) {
            Some(Row::App(i)) => self.start_menu.apps.get(*i).cloned(),
            _ => None,
        };
        if let Some(app) = app {
            self.launch_app(&app);
        }
    }

    fn launch_app(&mut self, app: &DesktopEntry) {
        self.spawn(&launch_command(&app.exec));
        self.close_start_menu();
    }

    fn strip_clicked(&mut self, item: StripItem) {
        // Usuário e energia abrem (ou fecham) a caixinha deles.
        if let Some(popup) = Popup::of_strip(item) {
            let m = &mut self.start_menu;
            m.popup = if m.popup == Some(popup) { None } else { Some(popup) };
            self.dirty = true;
            return;
        }
        let command = match item {
            StripItem::Documents => "$file_manager \"$(xdg-user-dir DOCUMENTS)\"",
            StripItem::Pictures => "$file_manager \"$(xdg-user-dir PICTURES)\"",
            _ => "olwm-settings",
        };
        self.spawn(command);
        self.close_start_menu();
    }

    fn popup_clicked(&mut self, item: PopupItem) {
        self.close_start_menu();
        match item {
            PopupItem::AccountSettings => self.spawn("olwm-settings users"),
            PopupItem::Lock => self.lock_screen(),
            PopupItem::Sleep => {
                // Bloqueia antes de suspender (ao acordar, pede a senha).
                self.lock_screen();
                self.spawn("systemctl suspend");
            }
            PopupItem::ShutDown => self.spawn("systemctl poweroff"),
            PopupItem::Restart => self.spawn("systemctl reboot"),
            PopupItem::SignOut => self.loop_signal.stop(),
        }
    }

    // ---------------------------------------------------------------------
    // Desenho
    // ---------------------------------------------------------------------

    /// O menu (se aberto), na frente de tudo.
    pub fn start_menu_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<OlwmElement>,
    ) {
        if !self.start_menu.open {
            return;
        }
        let m = &self.start_menu;
        let key = format!(
            "{scale}|{}|{}|{}|{:?}|{:?}|{:?}|{}|{}",
            m.search,
            m.scroll,
            m.rows.len(),
            m.hover,
            m.selected,
            m.popup,
            m.area.size.h,
            self.theme_generation
        );
        let fresh = matches!(&m.drawn, Some((k, _, _)) if *k == key);
        if !fresh {
            let pm = self.draw_start_menu(scale);
            let size_px = (pm.width() as i32, pm.height() as i32);
            let buffer = MemoryRenderBuffer::from_slice(
                pm.data(),
                Fourcc::Abgr8888,
                size_px,
                1,
                Transform::Normal,
                None,
            );
            self.start_menu.drawn = Some((key, buffer, size_px));
        }
        let m = &self.start_menu;
        let Some((_, buffer, size_px)) = &m.drawn else {
            return;
        };
        let src = Rectangle::from_size((size_px.0 as f64, size_px.1 as f64).into());
        let loc = m.area.loc.to_f64().to_physical(scale);
        let element = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            loc,
            buffer,
            None,
            Some(src),
            Some(m.area.size),
            Kind::Unspecified,
        );
        match element {
            Ok(e) => out.push(e.into()),
            Err(e) => tracing::warn!("start menu upload failed: {e:?}"),
        }
    }

    /// Monta a lista de itens (com posição) e desenha.
    fn draw_start_menu(&mut self, scale: f64) -> Pixmap {
        let h = self.start_menu.area.size.h;
        let row_icon_px = (ROW_ICON as f64 * scale).round() as u32;
        let tile_icon_px = (TILE_ICON as f64 * scale).round() as u32;

        // Ícones primeiro (precisam de `&mut self` para o cache).
        let visible = self.visible_rows();
        let mut row_icons = Vec::new();
        for (row, _) in &visible {
            let icon = match self.start_menu.rows[*row] {
                Row::App(i) => {
                    let name = self.start_menu.apps[i].icon.clone();
                    self.icon_by_name(&name, row_icon_px)
                }
                Row::Header(_) => None,
            };
            row_icons.push(icon);
        }
        let tile_icons: Vec<Option<Pixmap>> = self
            .start_menu
            .tiles
            .clone()
            .iter()
            .map(|t| self.icon_by_name(&t.icon, tile_icon_px))
            .collect();

        let m = &self.start_menu;
        let mut items = Vec::new();
        // A lista primeiro: a busca é desenhada depois, por cima de linha cortada.
        for ((row, y), icon) in visible.iter().zip(&row_icons) {
            let rect = [STRIP_W, *y, LIST_W, ROW_H];
            let item = match m.rows[*row] {
                Row::Header(letter) => MenuItem::Header { letter },
                Row::App(i) => MenuItem::AppRow {
                    icon: icon.as_ref(),
                    name: &m.apps[i].name,
                    highlight: m.hover == Some(MenuHit::Row(*row)) || m.selected == Some(*row),
                },
            };
            items.push(Placed { rect, item });
        }
        items.push(Placed {
            rect: [STRIP_W, 0, LIST_W, SEARCH_H],
            item: MenuItem::Search { text: &m.search },
        });
        for (i, item) in STRIP_ITEMS.iter().enumerate() {
            let glyph = match item {
                StripItem::User => Glyph::User,
                StripItem::Documents => Glyph::Folder,
                StripItem::Pictures => Glyph::Picture,
                StripItem::Settings => Glyph::Gear,
                StripItem::Power => Glyph::Power,
            };
            let hover = m.hover == Some(MenuHit::Strip(*item));
            let rect = [0, strip_item_y(i, h), STRIP_W, STRIP_W];
            items.push(Placed {
                rect,
                item: MenuItem::StripButton { glyph, hover },
            });
        }
        for (i, (tile, icon)) in m.tiles.iter().zip(&tile_icons).enumerate() {
            let (x, y) = tile_pos(i);
            let hover = m.hover == Some(MenuHit::Tile(i));
            items.push(Placed {
                rect: [x, y, TILE, TILE],
                item: MenuItem::Tile {
                    icon: icon.as_ref(),
                    name: &tile.name,
                    hover,
                },
            });
        }
        if let Some(popup) = m.popup {
            let top = popup.top(h);
            let box_h = popup.items().len() as i32 * ROW_H;
            items.push(Placed {
                rect: [STRIP_W, top, POPUP_W, box_h],
                item: MenuItem::PopupBox,
            });
            for (i, item) in popup.items().iter().enumerate() {
                let hover = m.hover == Some(MenuHit::Popup(*item));
                let rect = [STRIP_W, top + i as i32 * ROW_H, POPUP_W, ROW_H];
                items.push(Placed {
                    rect,
                    item: MenuItem::PopupRow {
                        label: item.label(),
                        hover,
                    },
                });
            }
        }
        let size = (m.area.size.w, h);
        render_start_menu(&mut self.text, &self.config.theme, size, scale, &items)
    }

    /// As linhas que aparecem na lista agora (índice e `y` no menu).
    fn visible_rows(&self) -> Vec<(usize, i32)> {
        let m = &self.start_menu;
        let mut out = Vec::new();
        for i in 0..m.rows.len() {
            let y = SEARCH_H + i as i32 * ROW_H - m.scroll;
            if y + ROW_H <= SEARCH_H || y >= m.area.size.h {
                continue;
            }
            out.push((i, y));
        }
        out
    }
}
