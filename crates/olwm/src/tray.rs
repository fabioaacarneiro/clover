//! A bandeja no painel: os ícones dos apps (StatusNotifierItem, crate `olwm-tray`) e o
//! menu do clique direito, desenhado pelo compositor como as caixinhas do menu Iniciar.
//!
//! - A bandeja roda em threads (o D-Bus pode demorar); os eventos chegam por um canal
//!   do laço de eventos e os cliques vão por `Tray::send`.
//! - Clique esquerdo: `Activate` (ou o menu, se o app pede `ItemIsMenu`); direito: o
//!   menu do app (ou `ContextMenu`, se ele desenha o próprio); meio: `SecondaryActivate`.
//! - Só liga na sessão de verdade (DRM) e nos testes com D-Bus próprio
//!   (`OLWM_TRAY=1`): no `--winit`, o nome da bandeja é do desktop por baixo.

use std::collections::HashMap;

use olwm_draw::Pixmap;
use olwm_draw::menu::{MENU_W, MenuRow, menu_height, render_menu, row_at};
use olwm_tray::{MenuEntry, Status, Tray, TrayCommand, TrayEvent, TrayItem};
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
    reexports::calloop::{EventLoop, channel},
    utils::{Logical, Point, Rectangle, Transform},
};

use crate::backend::CalloopData;
use crate::render::OlwmElement;
use crate::state::Olwm;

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
    pending_menu: Option<(String, Point<f64, Logical>)>,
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
    drawn: Option<(String, MemoryRenderBuffer, (i32, i32))>,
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
pub fn start(event_loop: &mut EventLoop<CalloopData>, state: &mut Olwm, real_session: bool) {
    let test_bus = std::env::var("OLWM_TRAY").as_deref() == Ok("1");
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

impl Olwm {
    fn tray_event(&mut self, event: TrayEvent) {
        match event {
            TrayEvent::Items(items) => {
                let t = &mut self.tray;
                t.items = items
                    .into_iter()
                    .filter(|i| i.status != Status::Passive)
                    .collect();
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
            olwm_draw::image::from_rgba(image.width, image.height, &image.rgba, px)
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
                if let Some(icon) = olwm_draw::image::load_icon(&file, px) {
                    return Some(icon);
                }
            }
            // `.../share/app/icons` com um tema dentro (`hicolor/22x22/...`).
            let path = std::path::Path::new(app_dir);
            if path.ends_with("icons")
                && let Some(parent) = path.parent()
            {
                let found =
                    olwm_apps::find_icon(name, px, &self.config.theme.icon_theme, &[parent.to_path_buf()]);
                if let Some(icon) = found.and_then(|f| olwm_draw::image::load_icon(&f, px)) {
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
        self.close_start_menu();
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
        let h = menu_height(&separators);
        let anchor = menu.anchor;
        let output = self.space.outputs().find_map(|o| {
            let geo = self.space.output_geometry(o)?;
            geo.to_f64().contains(anchor).then_some(geo)
        });
        let Some(screen) = output else {
            return Rectangle::new((anchor.x as i32, anchor.y as i32 - h).into(), (MENU_W, h).into());
        };
        let x = (anchor.x as i32)
            .min(screen.loc.x + screen.size.w - MENU_W)
            .max(screen.loc.x);
        let y = match self.panel_rect(screen) {
            Some(panel) if panel.loc.y > screen.loc.y => panel.loc.y - h,
            Some(panel) => panel.loc.y + panel.size.h,
            None => anchor.y as i32 - h,
        };
        Rectangle::new((x, y).into(), (MENU_W, h).into())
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
            self.close_tray_menu();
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
        out: &mut Vec<OlwmElement>,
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
        let fresh = matches!(&menu.drawn, Some((k, _, _)) if *k == key);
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
            let size_px = (pm.width() as i32, pm.height() as i32);
            let buffer = MemoryRenderBuffer::from_slice(
                pm.data(),
                Fourcc::Abgr8888,
                size_px,
                1,
                Transform::Normal,
                None,
            );
            if let Some(menu) = self.tray.menu.as_mut() {
                menu.drawn = Some((key, buffer, size_px));
            }
        }
        let Some(menu) = self.tray.menu.as_ref() else {
            return;
        };
        let Some((_, buffer, size_px)) = &menu.drawn else {
            return;
        };
        let src = Rectangle::from_size((size_px.0 as f64, size_px.1 as f64).into());
        let loc = menu.area.loc.to_f64().to_physical(scale);
        let element = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            loc,
            buffer,
            None,
            Some(src),
            Some(menu.area.size),
            Kind::Unspecified,
        );
        match element {
            Ok(e) => out.push(e.into()),
            Err(e) => tracing::warn!("tray menu upload failed: {e:?}"),
        }
    }
}
