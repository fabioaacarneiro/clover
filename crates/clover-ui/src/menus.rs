//! Menus no visual do Windows 10 escuro, desenhados dentro da janela numa camada por
//! cima (`Ui::overlay`): a barra de menus (File, Edit, View...), o menu de contexto
//! (botão direito) e os submenus (um nível, como View → Sort by).
//!
//! O app guarda um `MenuState` e, a cada quadro:
//!
//! ```ignore
//! self.menu.bar(ui, &[("File", file_items), ("View", view_items)]);
//! // ... o resto da janela ...
//! if let Some(id) = self.menu.show(ui) { self.run_command(&id); }  // por último
//! ```
//!
//! Um item escolhido volta como o texto `id` dele (ex.: `"file.new_tab"`); quem
//! decide o que fazer é o app. No teclado: setas sobem e descem, `Enter` escolhe,
//! seta para a direita abre o submenu, para a esquerda fecha, `Esc` fecha o menu.

use clover_config::Color;

use crate::input::Key;
use crate::ui::{Rect, Ui};
use crate::widgets::TEXT;

/// Altura de um item e de um separador (pontos).
const ITEM_H: f32 = 26.0;
const SEPARATOR_H: f32 = 9.0;
/// Espaço à esquerda (para a marca de "ligado") e à direita (atalho e setinha).
const LEFT_PAD: f32 = 32.0;
const RIGHT_PAD: f32 = 28.0;
/// Espaço entre o rótulo e o atalho.
const SHORTCUT_GAP: f32 = 40.0;
/// Altura da barra de menus.
pub const MENU_BAR_H: f32 = 26.0;

/// Cores dos menus do Windows 10 escuro (chapadas: sem sombra nem transparência).
const MENU_BG: Color = Color::hex(0x2B2B2B);
const MENU_BORDER: Color = Color::hex(0x5A5A5A);
const MENU_HOVER: Color = Color::hex(0x414141);
const MENU_TEXT: Color = Color::hex(0xFFFFFF);
const MENU_DISABLED: Color = Color::hex(0x6D6D6D);
const MENU_SHORTCUT: Color = Color::hex(0xA0A0A0);
const MENU_LINE: Color = Color::hex(0x4A4A4A);

/// Um item de menu.
#[derive(Clone, Debug, PartialEq)]
pub enum MenuItem {
    /// Uma ação: o `id` volta para o app quando escolhida.
    Action {
        id: String,
        label: String,
        /// O atalho mostrado à direita (só texto: quem trata a tecla é o app).
        shortcut: String,
        enabled: bool,
        /// Mostra a marca de "ligado" à esquerda (opções como Show hidden files).
        checked: bool,
        /// Mostra um ponto à esquerda: a escolhida entre opções que se excluem (como
        /// Large/Medium/Small icons).
        dot: bool,
    },
    Separator,
    /// Abre outra lista ao lado com o mouse em cima.
    Submenu {
        label: String,
        items: Vec<MenuItem>,
    },
}

impl MenuItem {
    /// Uma ação ativa, sem atalho e desmarcada.
    pub fn action(id: &str, label: &str) -> MenuItem {
        MenuItem::Action {
            id: id.to_string(),
            label: label.to_string(),
            shortcut: String::new(),
            enabled: true,
            checked: false,
            dot: false,
        }
    }

    pub fn separator() -> MenuItem {
        MenuItem::Separator
    }

    pub fn submenu(label: &str, items: Vec<MenuItem>) -> MenuItem {
        MenuItem::Submenu {
            label: label.to_string(),
            items,
        }
    }

    /// O mesmo item com o atalho mostrado à direita.
    pub fn shortcut(mut self, text: &str) -> MenuItem {
        if let MenuItem::Action { shortcut, .. } = &mut self {
            *shortcut = text.to_string();
        }
        self
    }

    /// O mesmo item ativo ou apagado (apagado não pode ser escolhido).
    pub fn enabled(mut self, value: bool) -> MenuItem {
        if let MenuItem::Action { enabled, .. } = &mut self {
            *enabled = value;
        }
        self
    }

    /// O mesmo item com ou sem a marca de "ligado".
    pub fn checked(mut self, value: bool) -> MenuItem {
        if let MenuItem::Action { checked, .. } = &mut self {
            *checked = value;
        }
        self
    }

    /// O mesmo item com ou sem o ponto de "escolhida".
    pub fn dot(mut self, value: bool) -> MenuItem {
        if let MenuItem::Action { dot, .. } = &mut self {
            *dot = value;
        }
        self
    }

    /// Pode receber o destaque do teclado (separadores e itens apagados não).
    fn selectable(&self) -> bool {
        match self {
            MenuItem::Action { enabled, .. } => *enabled,
            MenuItem::Separator => false,
            MenuItem::Submenu { .. } => true,
        }
    }

    fn height(&self) -> f32 {
        match self {
            MenuItem::Separator => SEPARATOR_H,
            _ => ITEM_H,
        }
    }
}

/// O menu aberto agora.
#[derive(Clone, Debug)]
struct OpenMenu {
    items: Vec<MenuItem>,
    /// Canto de cima à esquerda, em pontos da janela.
    x: f32,
    y: f32,
    /// Qual título da barra abriu este menu (`None` = menu de contexto).
    bar_index: Option<usize>,
    /// O submenu aberto (índice do item em `items`).
    submenu: Option<usize>,
    /// O item com o destaque do teclado (na lista de cima ou no submenu).
    highlight: Option<usize>,
    sub_highlight: Option<usize>,
    /// O menu acabou de abrir: o clique que o abriu não conta como "clique fora".
    just_opened: bool,
}

/// O estado dos menus de uma janela (só um aberto por vez).
#[derive(Clone, Debug, Default)]
pub struct MenuState {
    open: Option<OpenMenu>,
}

impl MenuState {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    /// Abre um menu de contexto com o canto em `(x, y)` (pontos da janela; em geral
    /// onde está o mouse: `ui.pointer_in_window()`).
    pub fn open_at(&mut self, x: f32, y: f32, items: Vec<MenuItem>) {
        self.open = Some(OpenMenu {
            items,
            x,
            y,
            bar_index: None,
            submenu: None,
            highlight: None,
            sub_highlight: None,
            just_opened: true,
        });
    }

    /// A barra de menus (os títulos lado a lado) na largura toda da área, com
    /// `MENU_BAR_H` de altura. Clicar num título abre o menu dele; com um aberto,
    /// passar o mouse sobre outro título troca de menu. Os itens podem mudar a cada
    /// quadro (marcas de "ligado"): o menu aberto pega os itens novos.
    pub fn bar(&mut self, ui: &mut Ui, menus: &[(&str, Vec<MenuItem>)]) {
        let bar = ui.allocate_tight(0.0, MENU_BAR_H);
        let bg = ui.theme().colors.window;
        ui.fill(bar, bg);
        let mut x = bar.x;
        for (index, (title, items)) in menus.iter().enumerate() {
            let (text_w, _) = ui.measure(title, TEXT);
            let title_rect = Rect::new(x, bar.y, text_w + 18.0, MENU_BAR_H);
            x += title_rect.w;
            let open_here = self.open.as_ref().and_then(|m| m.bar_index) == Some(index);
            if open_here && let Some(menu) = &mut self.open {
                menu.items = items.clone();
            }
            let id = ui.next_id(title);
            let resp = ui.interact(id, title_rect);
            // Com um menu da barra aberto, os títulos seguem o mouse (a camada do
            // menu tapa o resto da janela, então olha o mouse sem o bloqueio).
            let pointer_here = ui.pointer_unblocked().is_some_and(|p| title_rect.contains(p));
            let bar_menu_open = self.open.as_ref().is_some_and(|m| m.bar_index.is_some());
            if bar_menu_open && pointer_here && !open_here {
                self.open_from_bar(index, items.clone(), title_rect);
                ui.request_repaint();
            } else if resp.clicked || (pointer_here && ui.input().pressed && bar_menu_open) {
                if open_here {
                    self.open = None;
                } else {
                    self.open_from_bar(index, items.clone(), title_rect);
                }
                ui.request_repaint();
            }
            let highlighted = open_here || (pointer_here && (resp.hovered || bar_menu_open));
            if highlighted {
                ui.fill(title_rect, MENU_HOVER);
            }
            let text_color = ui.theme().colors.window_text;
            ui.draw_text_in(title, title_rect, title_rect.x + 9.0, TEXT, text_color);
        }
    }

    fn open_from_bar(&mut self, index: usize, items: Vec<MenuItem>, title: Rect) {
        self.open_at(title.x, title.y + title.h, items);
        if let Some(menu) = &mut self.open {
            menu.bar_index = Some(index);
        }
    }

    /// Desenha o menu aberto (chamar por último, com o `ui` da janela inteira) e
    /// devolve o `id` do item escolhido neste quadro.
    pub fn show(&mut self, ui: &mut Ui) -> Option<String> {
        let mut menu = self.open.take()?;
        let (window_w, window_h) = ui.window_size();
        let main_rect = place_menu(ui, &menu.items, menu.x, menu.y, window_w, window_h);
        let sub_rect = menu.submenu.and_then(|index| {
            let MenuItem::Submenu { items, .. } = &menu.items[index] else {
                return None;
            };
            let item_y = main_rect.y + 1.0 + offset_of(&menu.items, index);
            let rect = place_menu(
                ui,
                items,
                main_rect.x + main_rect.w - 2.0,
                item_y - 1.0,
                window_w,
                window_h,
            );
            // Sem espaço à direita, o submenu abre à esquerda do menu.
            let rect = if rect.x < main_rect.x + main_rect.w - 2.0 {
                Rect::new((main_rect.x - rect.w + 2.0).max(0.0), rect.y, rect.w, rect.h)
            } else {
                rect
            };
            Some(rect)
        });

        let mut keep_open = true;
        let mut chosen = keyboard(ui, &mut menu, &mut keep_open);

        // Clique fora de tudo (menu, submenu e, para os da barra, a própria barra
        // trata o clique no título) fecha sem escolher nada.
        let pointer = ui.pointer_in_window();
        let inside = |p: (f32, f32)| main_rect.contains(p) || sub_rect.is_some_and(|r| r.contains(p));
        let on_bar = menu.bar_index.is_some()
            && pointer.is_some_and(|p| p.1 < main_rect.y && p.1 >= main_rect.y - MENU_BAR_H);
        if ui.input().pressed && !menu.just_opened && !pointer.is_some_and(inside) && !on_bar {
            keep_open = false;
        }
        menu.just_opened = false;

        // A lista de cima.
        let items = menu.items.clone();
        let mut hovered_submenu = None;
        ui.overlay(main_rect, true, |ui| {
            let result = draw_items(ui, &items, main_rect, menu.highlight, menu.submenu);
            if let Some(index) = result.hovered {
                menu.highlight = Some(index);
                hovered_submenu = Some(matches!(items[index], MenuItem::Submenu { .. }).then_some(index));
            }
            if let Some(id) = result.clicked {
                chosen = Some(id);
            }
        });
        // Mouse em cima de um item: abre o submenu dele (ou fecha o que estava
        // aberto, se o item não tem submenu).
        if let Some(submenu) = hovered_submenu {
            if menu.submenu != submenu {
                menu.sub_highlight = None;
                ui.request_repaint();
            }
            menu.submenu = submenu;
        }

        // O submenu.
        if let (Some(index), Some(rect)) = (menu.submenu, sub_rect)
            && let MenuItem::Submenu { items, .. } = &menu.items[index]
        {
            let items = items.clone();
            ui.overlay(rect, true, |ui| {
                let result = draw_items(ui, &items, rect, menu.sub_highlight, None);
                if result.hovered.is_some() {
                    menu.sub_highlight = result.hovered;
                }
                if let Some(id) = result.clicked {
                    chosen = Some(id);
                }
            });
        }

        if chosen.is_none() && keep_open {
            self.open = Some(menu);
        } else {
            ui.request_repaint();
        }
        chosen
    }
}

impl Ui<'_> {
    /// O botão direito foi apertado neste quadro com o mouse em `rect` (para abrir um
    /// menu de contexto). Não conta se uma camada por cima tapa o lugar.
    pub fn right_clicked(&self, rect: Rect) -> bool {
        let right_pressed = self
            .input()
            .buttons
            .iter()
            .any(|b| b.button == crate::input::MouseButton::Right && b.pressed);
        right_pressed && self.pointer().is_some_and(|p| rect.contains(p))
    }
}

/// Teclado com o menu aberto: setas, `Enter`, `Esc`. Devolve o item escolhido.
fn keyboard(ui: &mut Ui, menu: &mut OpenMenu, keep_open: &mut bool) -> Option<String> {
    let mut chosen = None;
    for key in ui.input().keys.clone() {
        let in_submenu = menu.submenu.is_some() && menu.sub_highlight.is_some();
        match key {
            Key::Escape => {
                if menu.submenu.is_some() && in_submenu {
                    menu.submenu = None;
                    menu.sub_highlight = None;
                } else {
                    *keep_open = false;
                }
            }
            Key::Down | Key::Up => {
                let step = if key == Key::Down { 1 } else { -1 };
                if in_submenu {
                    let items = submenu_items(menu);
                    menu.sub_highlight = next_selectable(&items, menu.sub_highlight, step);
                } else {
                    menu.highlight = next_selectable(&menu.items, menu.highlight, step);
                    menu.submenu = None;
                }
            }
            Key::Right => {
                if let Some(index) = menu.highlight
                    && let MenuItem::Submenu { items, .. } = &menu.items[index]
                {
                    menu.submenu = Some(index);
                    menu.sub_highlight = next_selectable(items, None, 1);
                }
            }
            Key::Left => {
                menu.submenu = None;
                menu.sub_highlight = None;
            }
            Key::Enter => {
                let (items, highlight) = if in_submenu {
                    (submenu_items(menu), menu.sub_highlight)
                } else {
                    (menu.items.clone(), menu.highlight)
                };
                match highlight.and_then(|i| items.get(i)) {
                    Some(MenuItem::Action {
                        id, enabled: true, ..
                    }) => chosen = Some(id.clone()),
                    Some(MenuItem::Submenu { items, .. }) => {
                        menu.submenu = highlight;
                        menu.sub_highlight = next_selectable(items, None, 1);
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        ui.request_repaint();
    }
    chosen
}

/// Os itens do submenu aberto (vazio se nenhum).
fn submenu_items(menu: &OpenMenu) -> Vec<MenuItem> {
    match menu.submenu.map(|i| &menu.items[i]) {
        Some(MenuItem::Submenu { items, .. }) => items.clone(),
        _ => Vec::new(),
    }
}

/// O próximo item que pode ter destaque, andando `step` (1 ou -1) a partir de
/// `from` e dando a volta na lista.
pub fn next_selectable(items: &[MenuItem], from: Option<usize>, step: i32) -> Option<usize> {
    let count = items.len() as i32;
    if count == 0 {
        return None;
    }
    let mut index = match from {
        Some(i) => i as i32,
        None if step > 0 => -1,
        None => count,
    };
    for _ in 0..count {
        index = (index + step).rem_euclid(count);
        if items[index as usize].selectable() {
            return Some(index as usize);
        }
    }
    None
}

/// Distância do topo da lista até o item `index`.
fn offset_of(items: &[MenuItem], index: usize) -> f32 {
    items.iter().take(index).map(MenuItem::height).sum()
}

/// Onde a lista fica: o tamanho pelos textos, empurrada para dentro da janela.
fn place_menu(ui: &mut Ui, items: &[MenuItem], x: f32, y: f32, window_w: f32, window_h: f32) -> Rect {
    let (width, height) = menu_size(ui, items);
    let x = x.min(window_w - width).max(0.0);
    let y = if y + height > window_h {
        (window_h - height).max(0.0)
    } else {
        y
    };
    Rect::new(x, y, width, height)
}

/// Largura (o rótulo e o atalho mais largos) e altura de uma lista.
fn menu_size(ui: &mut Ui, items: &[MenuItem]) -> (f32, f32) {
    let mut label_w: f32 = 0.0;
    let mut shortcut_w: f32 = 0.0;
    for item in items {
        match item {
            MenuItem::Action { label, shortcut, .. } => {
                label_w = label_w.max(ui.measure(label, TEXT).0);
                if !shortcut.is_empty() {
                    shortcut_w = shortcut_w.max(ui.measure(shortcut, TEXT).0);
                }
            }
            MenuItem::Submenu { label, .. } => label_w = label_w.max(ui.measure(label, TEXT).0),
            MenuItem::Separator => {}
        }
    }
    let gap = if shortcut_w > 0.0 { SHORTCUT_GAP } else { 0.0 };
    let width = (LEFT_PAD + label_w + gap + shortcut_w + RIGHT_PAD).max(160.0);
    let height: f32 = items.iter().map(MenuItem::height).sum();
    // A borda de 1 ponto em volta.
    (width + 2.0, height + 2.0)
}

/// O que aconteceu com a lista neste quadro.
struct ItemsResult {
    hovered: Option<usize>,
    clicked: Option<String>,
}

/// Desenha uma lista de itens no retângulo `rect` e vê o mouse em cima dela.
fn draw_items(
    ui: &mut Ui,
    items: &[MenuItem],
    rect: Rect,
    highlight: Option<usize>,
    open_submenu: Option<usize>,
) -> ItemsResult {
    ui.fill(rect, MENU_BG);
    ui.stroke(rect, 1.0, MENU_BORDER);
    let mut result = ItemsResult {
        hovered: None,
        clicked: None,
    };
    let mut y = rect.y + 1.0;
    for (index, item) in items.iter().enumerate() {
        let row = Rect::new(rect.x + 1.0, y, rect.w - 2.0, item.height());
        y += row.h;
        let MenuItem::Separator = item else {
            let id = ui.next_id("menu-item");
            let resp = ui.interact(id, row);
            if resp.hovered {
                result.hovered = Some(index);
            }
            let lit = resp.hovered || highlight == Some(index) || open_submenu == Some(index);
            if lit && item.selectable() {
                ui.fill(row, MENU_HOVER);
            }
            draw_item(ui, item, row);
            if resp.clicked
                && let MenuItem::Action {
                    id, enabled: true, ..
                } = item
            {
                result.clicked = Some(id.clone());
            }
            continue;
        };
        ui.fill(Rect::new(row.x + 8.0, row.y + 4.0, row.w - 16.0, 1.0), MENU_LINE);
    }
    result
}

/// Rótulo, atalho, marca de "ligado" e setinha de submenu de um item.
fn draw_item(ui: &mut Ui, item: &MenuItem, row: Rect) {
    match item {
        MenuItem::Action {
            label,
            shortcut,
            enabled,
            checked,
            dot,
            ..
        } => {
            let color = if *enabled { MENU_TEXT } else { MENU_DISABLED };
            if *checked {
                draw_check(ui, row.x + 11.0, row.y + 8.0, color);
            }
            if *dot {
                // Espessura 0 = círculo cheio.
                ui.circle(row.x + 16.0, row.y + row.h / 2.0, 3.0, 0.0, color);
            }
            ui.draw_text_in(label, row, row.x + LEFT_PAD, TEXT, color);
            if !shortcut.is_empty() {
                let (w, _) = ui.measure(shortcut, TEXT);
                let shortcut_color = if *enabled { MENU_SHORTCUT } else { MENU_DISABLED };
                ui.draw_text_in(shortcut, row, row.x + row.w - RIGHT_PAD - w, TEXT, shortcut_color);
            }
        }
        MenuItem::Submenu { label, .. } => {
            ui.draw_text_in(label, row, row.x + LEFT_PAD, TEXT, MENU_TEXT);
            crate::choosers::draw_chevron_right(ui, row.x + row.w - 18.0, row.y + 9.0, MENU_TEXT);
        }
        MenuItem::Separator => {}
    }
}

/// A marca de "ligado" (✓) de 10×7 pontos com o canto em `(x, y)`, em traços de 1
/// ponto (como as setinhas).
fn draw_check(ui: &mut Ui, x: f32, y: f32, color: Color) {
    // A perninha curta descendo e a comprida subindo.
    for i in 0..4 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + 3.0 + i, 1.0, 1.0), color);
    }
    for i in 0..7 {
        let i = i as f32;
        ui.fill(Rect::new(x + 3.0 + i, y + 6.0 - i, 1.0, 1.0), color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Input;
    use crate::ui::Memory;
    use crate::widgets::tests::{at, frame};

    fn click_at(x: f32, y: f32) -> [Input; 2] {
        let press = Input {
            pressed: true,
            button_down: true,
            ..at(x, y)
        };
        let release = Input {
            released: true,
            ..at(x, y)
        };
        [press, release]
    }

    fn file_menu() -> Vec<MenuItem> {
        vec![
            MenuItem::action("new_tab", "New Tab").shortcut("Ctrl+T"),
            MenuItem::separator(),
            MenuItem::action("disabled", "Paste").enabled(false),
            MenuItem::submenu(
                "Sort by",
                vec![
                    MenuItem::action("sort.name", "Name").checked(true),
                    MenuItem::action("sort.size", "Size"),
                ],
            ),
            MenuItem::action("exit", "Exit"),
        ]
    }

    /// Um quadro com a barra (File e View), um botão embaixo dela e o menu aberto
    /// por cima. Devolve (item escolhido, botão clicado).
    fn bar_frame(mem: &mut Memory, state: &mut MenuState, input: &Input) -> (Option<String>, bool) {
        let (out, _) = frame(mem, input, |ui| {
            state.bar(
                ui,
                &[
                    ("File", file_menu()),
                    ("View", vec![MenuItem::action("refresh", "Refresh")]),
                ],
            );
            let button = ui.button("Under the menu").clicked;
            (state.show(ui), button)
        });
        out
    }

    #[test]
    fn barra_abre_e_escolhe() {
        let mut mem = Memory::default();
        let mut state = MenuState::default();
        // Clicar em "File" abre o menu.
        for input in click_at(10.0, 10.0) {
            bar_frame(&mut mem, &mut state, &input);
        }
        assert!(state.is_open());
        // O primeiro item fica logo abaixo da barra (y 27..53).
        let mut chosen = None;
        for input in click_at(40.0, 40.0) {
            chosen = bar_frame(&mut mem, &mut state, &input).0.or(chosen);
        }
        assert_eq!(chosen.as_deref(), Some("new_tab"));
        assert!(!state.is_open());
    }

    #[test]
    fn clique_fora_fecha_sem_apertar_o_que_esta_embaixo() {
        let mut mem = Memory::default();
        let mut state = MenuState::default();
        for input in click_at(10.0, 10.0) {
            bar_frame(&mut mem, &mut state, &input);
        }
        // O botão fica embaixo da barra, à esquerda (debaixo do menu). Um clique
        // longe do menu fecha o menu e não aperta nada.
        let mut button = false;
        for input in click_at(380.0, 280.0) {
            button |= bar_frame(&mut mem, &mut state, &input).1;
        }
        assert!(!state.is_open());
        assert!(!button);
        // Com o menu fechado, o botão funciona de novo.
        for input in click_at(20.0, 40.0) {
            button |= bar_frame(&mut mem, &mut state, &input).1;
        }
        assert!(button);
    }

    #[test]
    fn item_apagado_nao_escolhe_e_submenu_abre_com_o_mouse() {
        let mut mem = Memory::default();
        let mut state = MenuState::default();
        for input in click_at(10.0, 10.0) {
            bar_frame(&mut mem, &mut state, &input);
        }
        // "Paste" (apagado): 27 + 26 + 9 = 62..88.
        let mut chosen = None;
        for input in click_at(40.0, 70.0) {
            chosen = bar_frame(&mut mem, &mut state, &input).0.or(chosen);
        }
        assert_eq!(chosen, None);
        assert!(state.is_open());
        // Mouse em "Sort by" (88..114) abre o submenu à direita; clicar em "Size".
        bar_frame(&mut mem, &mut state, &at(40.0, 100.0));
        bar_frame(&mut mem, &mut state, &at(40.0, 100.0));
        let sub_x = 230.0;
        for input in click_at(sub_x, 88.0 + 26.0 + 13.0) {
            chosen = bar_frame(&mut mem, &mut state, &input).0.or(chosen);
        }
        assert_eq!(chosen.as_deref(), Some("sort.size"));
    }

    #[test]
    fn teclado_e_esc() {
        let mut mem = Memory::default();
        let mut state = MenuState::default();
        state.open_at(50.0, 50.0, file_menu());
        let keys = |list: Vec<Key>| Input {
            keys: list,
            ..at(390.0, 290.0)
        };
        // Para baixo duas vezes pula o separador e o apagado: chega em "Sort by";
        // direita abre o submenu no primeiro item; Enter escolhe "Name".
        let mut chosen = None;
        for input in [
            keys(vec![Key::Down, Key::Down]),
            keys(vec![Key::Right]),
            keys(vec![Key::Enter]),
        ] {
            let (out, _) = frame(&mut mem, &input, |ui| state.show(ui));
            chosen = out.or(chosen);
        }
        assert_eq!(chosen.as_deref(), Some("sort.name"));
        // Esc fecha um menu de contexto.
        state.open_at(50.0, 50.0, file_menu());
        frame(&mut mem, &keys(vec![Key::Escape]), |ui| state.show(ui));
        assert!(!state.is_open());
    }

    #[test]
    fn proximo_selecionavel_da_a_volta() {
        let items = file_menu();
        assert_eq!(next_selectable(&items, None, 1), Some(0));
        assert_eq!(next_selectable(&items, Some(0), 1), Some(3));
        assert_eq!(next_selectable(&items, Some(4), 1), Some(0));
        assert_eq!(next_selectable(&items, None, -1), Some(4));
        assert_eq!(next_selectable(&[MenuItem::separator()], None, 1), None);
    }

    #[test]
    fn menu_fica_dentro_da_janela() {
        let mut mem = Memory::default();
        let mut state = MenuState::default();
        // Aberto quase no canto de baixo à direita: vai para dentro (janela 400×300).
        state.open_at(390.0, 290.0, file_menu());
        let (_, pm) = frame(&mut mem, &at(0.0, 0.0), |ui| state.show(ui));
        // A borda direita do menu encosta na borda da janela.
        assert_eq!(clover_draw::pixel(&pm, 399, 299), Some(MENU_BORDER));
    }
}
