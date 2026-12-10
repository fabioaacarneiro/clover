//! A navegação no estilo do Windows 10: o painel da esquerda de uma categoria
//! (voltar, Home, busca "Find a setting", nome da categoria e subpáginas com ícone),
//! a busca com a lista de resultados (também usada na página inicial) e os links
//! "Related settings" no fim das páginas.

use clover_draw::settings_icons::SettingsIcon;
use clover_ui::input::Key;
use clover_ui::widgets::{TEXT, id_from};
use clover_ui::{Rect, Ui};

use crate::Settings;
use crate::catalog::{self, Category, Page};

/// Largura do painel da esquerda (pontos).
pub const NAV_W: f32 = 300.0;
/// Altura de cada linha do painel e da lista de resultados.
const ROW_H: f32 = 40.0;
/// Lado dos ícones das linhas.
const ICON: f32 = 16.0;

/// O que o usuário pediu no painel da esquerda.
pub enum NavAction {
    Back,
    Open(Page),
}

/// O ícone de cada página.
pub fn page_icon(page: Page) -> SettingsIcon {
    match page {
        Page::Home => SettingsIcon::Home,
        Page::Display => SettingsIcon::Display,
        Page::Sound => SettingsIcon::Sound,
        Page::Power => SettingsIcon::Power,
        Page::Multitasking => SettingsIcon::Multitasking,
        Page::About => SettingsIcon::About,
        Page::Bluetooth => SettingsIcon::Bluetooth,
        Page::Mouse => SettingsIcon::Mouse,
        Page::Keyboard => SettingsIcon::Keyboard,
        Page::Shortcuts => SettingsIcon::Shortcuts,
        Page::Status => SettingsIcon::Network,
        Page::Wifi => SettingsIcon::Wifi,
        Page::Background => SettingsIcon::Background,
        Page::Colors => SettingsIcon::Colors,
        Page::Taskbar => SettingsIcon::Taskbar,
        Page::Fonts => SettingsIcon::Fonts,
        Page::Startup => SettingsIcon::Startup,
        Page::Users => SettingsIcon::Users,
    }
}

/// O ícone de cada categoria (nos ladrilhos da página inicial).
pub fn category_icon(category: Category) -> SettingsIcon {
    match category {
        Category::System => SettingsIcon::System,
        Category::Devices => SettingsIcon::Devices,
        Category::Network => SettingsIcon::Network,
        Category::Personalization => SettingsIcon::Personalization,
        Category::Apps => SettingsIcon::Apps,
        Category::Accounts => SettingsIcon::Accounts,
    }
}

impl Settings {
    /// O painel da esquerda de uma categoria. Devolve o que foi clicado.
    pub fn nav_pane(&mut self, ui: &mut Ui, category: Category) -> Option<NavAction> {
        let mut action = None;
        ui.space(4.0);
        // Voltar: apagado (e sem efeito) quando não há página anterior.
        let can_go_back = !self.history.is_empty();
        if nav_row(ui, "nav-back", SettingsIcon::Back, "Settings", false, can_go_back) {
            action = Some(NavAction::Back);
        }
        if nav_row(ui, "nav-home", SettingsIcon::Home, "Home", false, true) {
            action = Some(NavAction::Open(Page::Home));
        }
        // A busca e o nome da categoria ficam recuados 16 pontos.
        let (left, top) = ui.cursor();
        ui.set_cursor(left + 16.0, top + 8.0);
        if let Some(page) = self.find_box(ui, NAV_W - 32.0) {
            action = Some(NavAction::Open(page));
        }
        ui.space(12.0);
        ui.subheading(category.label());
        let (_, below) = ui.cursor();
        ui.set_cursor(left, below + 4.0);
        for page in category.pages() {
            let id = format!("nav-{}", page.label());
            if nav_row(ui, &id, page_icon(*page), page.label(), self.page == *page, true) {
                action = Some(NavAction::Open(*page));
            }
        }
        action
    }

    /// O campo "Find a setting" com a lista de resultados logo embaixo (que empurra o
    /// que vem depois). Clique num resultado ou Enter abre; Esc apaga a busca.
    pub fn find_box(&mut self, ui: &mut Ui, width: f32) -> Option<Page> {
        ui.text_input_width("find", &mut self.find, "Find a setting", width);
        let focused = ui.is_focused("find");
        if focused && ui.key_pressed(Key::Escape) {
            self.find.clear();
            ui.clear_focus();
        }
        if self.find.trim().is_empty() {
            return None;
        }
        let results = catalog::search(&self.find);
        if focused && ui.key_pressed(Key::Enter) {
            ui.clear_focus();
            return results.first().copied();
        }
        if results.is_empty() {
            ui.label_dim("No results");
            return None;
        }
        let mut picked = None;
        for page in results {
            let id = format!("find-{}", page.label());
            let r = ui.allocate_tight(width, ROW_H);
            if icon_row(ui, &id, r, page_icon(page), page.label(), false, true) {
                picked = Some(page);
            }
        }
        picked
    }
}

/// Uma linha do painel (40 pontos, largura toda): ícone a 16 da borda, texto a 48,
/// a marca na cor de destaque quando `selected`. Devolve se foi clicada.
fn nav_row(ui: &mut Ui, id: &str, icon: SettingsIcon, label: &str, selected: bool, enabled: bool) -> bool {
    let r = ui.allocate_tight(0.0, ROW_H);
    icon_row(ui, id, r, icon, label, selected, enabled)
}

/// O desenho e o clique de uma linha com ícone em `r`.
fn icon_row(
    ui: &mut Ui,
    id: &str,
    r: Rect,
    icon: SettingsIcon,
    label: &str,
    selected: bool,
    enabled: bool,
) -> bool {
    let resp = ui.interact(id_from(id), r);
    let colors = ui.theme().colors.clone();
    if enabled && resp.hovered {
        ui.fill(r, colors.control);
    }
    if selected {
        ui.fill(Rect::new(r.x, r.y + 8.0, 4.0, r.h - 16.0), colors.accent);
    }
    let color = if enabled {
        colors.window_text
    } else {
        colors.text_dim
    };
    ui.settings_icon(icon, r.x + 16.0, r.y + (r.h - ICON) / 2.0, ICON, color);
    ui.draw_text_in(label, r, r.x + 48.0, TEXT, color);
    enabled && resp.clicked
}

/// O bloco "Related settings" no fim da página (se ela tem links). Devolve a página
/// do link clicado.
pub fn related_settings(ui: &mut Ui, page: Page) -> Option<Page> {
    if page.related().is_empty() {
        return None;
    }
    ui.space(24.0);
    ui.subheading("Related settings");
    let mut picked = None;
    for linked in page.related() {
        if link(ui, &format!("related-{}", linked.label()), linked.label()) {
            picked = Some(*linked);
        }
    }
    picked
}

/// Um link: texto na cor de destaque, sublinhado quando o mouse está em cima.
fn link(ui: &mut Ui, id: &str, label: &str) -> bool {
    let (w, h) = ui.measure(label, TEXT);
    let line = ui.allocate(0.0, 28.0);
    let r = Rect::new(line.x, line.y, w, line.h);
    let resp = ui.interact(id_from(id), r);
    let accent = ui.theme().colors.accent;
    ui.draw_text_in(label, r, r.x, TEXT, accent);
    if resp.hovered {
        let underline_y = (r.y + (r.h + h) / 2.0).round();
        ui.fill(Rect::new(r.x, underline_y, w, 1.0), accent);
    }
    resp.clicked
}
