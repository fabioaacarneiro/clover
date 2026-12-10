//! A bandeja no painel: os ícones dos apps (StatusNotifierItem, crate `clover-tray`) e o
//! menu do clique direito, desenhado pelo compositor como as caixinhas do menu Iniciar.
//!
//! - A bandeja roda em threads (o D-Bus pode demorar); os eventos chegam por um canal
//!   do laço de eventos e os cliques vão por `Tray::send`.
//! - Clique esquerdo: `Activate` (ou o menu, se o app pede `ItemIsMenu`); direito: o
//!   menu do app (ou `ContextMenu`, se ele desenha o próprio); meio: `SecondaryActivate`.
//! - Só liga na sessão de verdade (DRM) e nos testes com D-Bus próprio
//!   (`CLOVER_TRAY=1`): no `--winit`, o nome da bandeja é do desktop por baixo.

use std::collections::HashMap;

use clover_draw::Pixmap;
use clover_draw::menu::{MENU_W, MenuRow, menu_height, render_menu, row_at};
use clover_tray::{MenuEntry, Status, Tray, TrayCommand, TrayEvent, TrayItem};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    reexports::calloop::{EventLoop, channel},
    utils::{Logical, Point, Rectangle},
};

use crate::backend::CalloopData;
use crate::render::CloverElement;
use crate::state::Clover;

/// O número da linha "‹ Back" que volta de um submenu (nenhum app usa números negativos).
const BACK_ID: i32 = i32::MIN;

/// O estado da bandeja.
#[derive(Default)]
pub struct TrayState {
    tray: Option<Tray>,
    /// Os itens que aparecem (os `Passive` ficam escondidos, como no Windows).
    pub items: Vec<TrayItem>,
    /// Muda a cada lista nova (o painel e os ícones são refeitos).
    pub generation: u64,
    /// Ícones prontos: (item, geração, pixels) → imagem.
    icons: HashMap<(String, u64, u32), Option<Pixmap>>,
    /// O menu pedido (item e onde foi o clique) até ele chegar do app.
    pub pending_menu: Option<(String, Point<f64, Logical>)>,
    pub menu: Option<TrayMenu>,
}

/// O menu aberto.
pub struct TrayMenu {
    key: String,
    /// O menu de cima e os submenus abertos (o último é o que aparece).
    stack: Vec<MenuEntry>,
    /// Onde o clique foi (o menu abre acima do painel, a partir dali).
    anchor: Point<f64, Logical>,
    pub area: Rectangle<i32, Logical>,
    hover: Option<usize>,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

impl TrayMenu {
    /// As linhas do menu que aparece (num submenu, "‹ Back" em cima).
    fn entries(&self) -> Vec<MenuEntry> {
        let Some(current) = self.stack.last() else {
            return Vec::new();
        };
        let mut entries = Vec::new();
        if self.stack.len() > 1 {
            entries.push(MenuEntry {
                id: BACK_ID,
                label: "\u{2039} Back".into(),
                enabled: true,
                ..MenuEntry::default()
            });
        }
        entries.extend(current.children.iter().cloned());
        entries
    }
}

/// Liga a bandeja (só na sessão de verdade e nos testes com D-Bus próprio).
pub fn start(event_loop: &mut EventLoop<CalloopData>, state: &mut Clover, real_session: bool) {
    let test_bus = std::env::var("CLOVER_TRAY").as_deref() == Ok("1");
    if !real_session && !test_bus {
        return;
    }
    let (sender, receiver) = channel::channel::<TrayEvent>();
    let tray = Tray::start(move |event| {
        let _ = sender.send(event);
    });
    let Some(tray) = tray else { return };
    let result = event_loop.handle().insert_source(receiver, |event, _, data| {
        if let channel::Event::Msg(event) = event {
            data.state.tray_event(event);
        }
    });
    match result {
        Ok(_) => state.tray.tray = Some(tray),
        Err(e) => tracing::warn!("tray: {e}"),
    }
}

impl Clover {
    fn tray_event(&mut self, event: TrayEvent) {
        match event {
            TrayEvent::Items(items) => {
                let t = &mut self.tray;
                let known: Vec<String> = t.items.iter().map(|i| i.id.clone()).collect();
                t.items = items
                    .into_iter()
                    .filter(|i| i.status != Status::Passive)
                    .collect();
                // O id é o que vai em `panel.tray_pinned`: o log diz qual é.
                for item in &t.items {
                    if !known.contains(&item.id) {
                        tracing::info!("tray: new icon {}", item.id);
                    }
                }
                t.generation += 1;
                t.icons.clear();
                tracing::info!("tray: {} items", t.items.len());
            }
            TrayEvent::Menu { key, root } => {
                // Só abre o que foi pedido por último (um menu atrasado não aparece).
                let Some((wanted, anchor)) = self.tray.pending_menu.take() else {
                    return;
                };
                if wanted == key && !root.children.is_empty() {
                    self.open_tray_menu(key, root, anchor);
                }
            }
        }
        self.dirty = true;
    }

    fn tray_send(&self, command: TrayCommand) {
        if let Some(tray) = &self.tray.tray {
            tray.send(command);
        }
    }

    /// Clique no ícone `index` da bandeja com o botão `button` (códigos do Linux).
    pub fn tray_clicked(&mut self, index: usize, button: u32) {
        let Some(item) = self.tray.items.get(index).cloned() else {
            return;
        };
        let pos = self.pointer_location;
        let (x, y) = (pos.x as i32, pos.y as i32);
        let key = item.key.clone();
        let wants_menu = match button {
            crate::input::BTN_LEFT => item.item_is_menu && item.menu,
            crate::input::BTN_RIGHT => item.menu,
            _ => false,
        };
        if wants_menu {
            self.tray.pending_menu = Some((key.clone(), pos));
            self.tray_send(TrayCommand::OpenMenu { key });
            return;
        }
        let command = match button {
            crate::input::BTN_LEFT => TrayCommand::Activate { key, x, y },
            crate::input::BTN_RIGHT => TrayCommand::ContextMenu { key, x, y },
            _ => TrayCommand::SecondaryActivate { key, x, y },
        };
        self.tray_send(command);
    }

    /// O ícone de um item com `px` pixels: do tema (pelo nome, também na pasta do app)
    /// ou a imagem que o app mandou.
    pub fn tray_icon(&mut self, item: &TrayItem, px: u32) -> Option<Pixmap> {
        let key = (item.key.clone(), self.tray.generation, px);
        if let Some(icon) = self.tray.icons.get(&key) {
            return icon.clone();
        }
        let from_theme = (!item.icon_name.is_empty())
            .then(|| self.tray_theme_icon(&item.icon_name, &item.icon_theme_path, px))
            .flatten();
        let icon = from_theme.or_else(|| {
            let image = item.pixmap.as_ref()?;
            clover_draw::image::from_rgba(image.width, image.height, &image.rgba, px)
        });
        self.tray.icons.insert(key, icon.clone());
        icon
    }

    /// Um ícone pelo nome: primeiro na pasta que o app indicou (`IconThemePath`), depois
    /// no tema de ícones.
    fn tray_theme_icon(&mut self, name: &str, app_dir: &str, px: u32) -> Option<Pixmap> {
        if !app_dir.is_empty() {
            for ext in ["png", "svg"] {
                let file = std::path::Path::new(app_dir).join(format!("{name}.{ext}"));
                if let Some(icon) = clover_draw::image::load_icon(&file, px) {
                    return Some(icon);
                }
            }
            // `.../share/app/icons` com um tema dentro (`hicolor/22x22/...`).
            let path = std::path::Path::new(app_dir);
            if path.ends_with("icons")
                && let Some(parent) = path.parent()
            {
                let found =
                    clover_apps::find_icon(name, px, &self.config.theme.icon_theme, &[parent.to_path_buf()]);
                if let Some(icon) = found.and_then(|f| clover_draw::image::load_icon(&f, px)) {
                    return Some(icon);
                }
            }
        }
        self.icon_by_name(name, px)
    }

    // ---------------------------------------------------------------------
    // Menu
    // ---------------------------------------------------------------------

    fn open_tray_menu(&mut self, key: String, root: MenuEntry, anchor: Point<f64, Logical>) {
        // Se o menu veio de um ícone da caixinha da seta, ela continua aberta embaixo.
        let overflow = match self.popup.take() {
            Some(popup @ crate::popups::Popup::TrayOverflow(_)) => Some(popup),
            _ => None,
        };
        self.close_popups();
        self.popup = overflow;
        let mut menu = TrayMenu {
            key,
            stack: vec![root],
            anchor,
            area: Rectangle::default(),
            hover: None,
            drawn: None,
        };
        menu.area = self.tray_menu_area(&menu);
        self.tray.menu = Some(menu);
        self.dirty = true;
    }

    /// Onde o menu fica: acima do painel (ou abaixo, com o painel em cima), a partir do
    /// clique, sem passar da borda do monitor.
    fn tray_menu_area(&self, menu: &TrayMenu) -> Rectangle<i32, Logical> {
        let separators: Vec<bool> = menu.entries().iter().map(|e| e.separator).collect();
        let mut area = self.panel_menu_area(menu.anchor, MENU_W, menu_height(&separators));
        // Com a caixinha da seta aberta, o menu fica acima dela.
        if let Some(overflow) = self.tray_overflow_area() {
            let panel_on_top = area.loc.y >= overflow.loc.y + overflow.size.h;
            area.loc.y = if panel_on_top {
                overflow.loc.y + overflow.size.h
            } else {
                overflow.loc.y - area.size.h
            };
        }
        area
    }

    pub fn close_tray_menu(&mut self) {
        if self.tray.menu.take().is_some() {
            self.dirty = true;
        }
    }

    pub fn over_tray_menu(&self, p: Point<f64, Logical>) -> bool {
        self.tray
            .menu
            .as_ref()
            .is_some_and(|m| m.area.to_f64().contains(p))
    }

    /// A linha do menu em `p` (se o menu estiver aberto e `p` estiver numa linha).
    fn tray_menu_row(&self, p: Point<f64, Logical>) -> Option<usize> {
        let menu = self.tray.menu.as_ref()?;
        if !menu.area.to_f64().contains(p) {
            return None;
        }
        let separators: Vec<bool> = menu.entries().iter().map(|e| e.separator).collect();
        row_at(&separators, (p.y - menu.area.loc.y as f64) as i32)
    }

    pub fn tray_menu_motion(&mut self, p: Point<f64, Logical>) {
        let hover = self.tray_menu_row(p);
        if let Some(menu) = self.tray.menu.as_mut()
            && menu.hover != hover
        {
            menu.hover = hover;
            self.dirty = true;
        }
    }

    /// Clique com o menu aberto: numa linha faz a ação; fora, fecha.
    pub fn tray_menu_press(&mut self, p: Point<f64, Logical>) {
        if !self.over_tray_menu(p) {
            self.close_tray_menu();
            return;
        }
        let Some(row) = self.tray_menu_row(p) else { return };
        let Some(menu) = self.tray.menu.as_mut() else {
            return;
        };
        let Some(entry) = menu.entries().get(row).cloned() else {
            return;
        };
        if entry.separator || !entry.enabled {
            return;
        }
        if entry.id == BACK_ID {
            menu.stack.pop();
        } else if !entry.children.is_empty() {
            menu.stack.push(entry);
        } else {
            let key = menu.key.clone();
            // Fecha também a caixinha dos ícones escondidos, se o menu veio dela.
            self.close_popups();
            self.tray_send(TrayCommand::MenuClicked { key, id: entry.id });
            return;
        }
        // Submenu aberto ou fechado: o menu muda de tamanho.
        menu.hover = None;
        let area = {
            let menu = self.tray.menu.as_ref().expect("menu aberto");
            self.tray_menu_area(menu)
        };
        if let Some(menu) = self.tray.menu.as_mut() {
            menu.area = area;
        }
        self.dirty = true;
    }

    /// O menu (se aberto), na frente de tudo.
    pub fn tray_menu_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let Some(menu) = self.tray.menu.as_ref() else {
            return;
        };
        let entries = menu.entries();
        let key = format!(
            "{scale}|{:?}|{}|{}|{}",
            menu.hover,
            menu.stack.len(),
            entries.len(),
            self.theme_generation
        );
        let fresh = matches!(&menu.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let rows: Vec<MenuRow> = entries
                .iter()
                .map(|e| MenuRow {
                    label: &e.label,
                    enabled: e.enabled,
                    separator: e.separator,
                    checked: e.checked,
                    submenu: !e.children.is_empty(),
                })
                .collect();
            let pm = render_menu(&mut self.text, &self.config.theme, &rows, menu.hover, scale);
            if let Some(menu) = self.tray.menu.as_mut() {
                menu.drawn = Some((key, pm));
            }
        }
        let Some(menu) = self.tray.menu.as_ref() else {
            return;
        };
        let Some((_, list)) = &menu.drawn else {
            return;
        };
        let loc = menu.area.loc;
        let list = list.clone();
        self.piece_elements(renderer, "tray menu", &list, loc, scale, out);
    }
}
