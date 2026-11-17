//! O desenho do gerenciador de arquivos, como o Explorador do Windows 10 no modo
//! escuro:
//!
//! ```text
//!   ┌ File │ Home │ View ─────────────────────────────────────────────┐ abas
//!   │ [✂ Cut] [⧉ Copy] [📋 Paste] │ [🗑 Delete] [✎ Rename] │ [📁+ New] │ faixa de opções
//!   │   Clipboard                 │  Organize              │  New      │
//!   ├ ← → ↑ │ 🏠 Home › Documents                  │ 🔍 Search Documents ┤ endereço
//!   │ Quick access     │ Name          Date modified   Type     Size   │
//!   │   🏠 Home        │ 📁 Projects   17/11/2026 ...  File folder      │ painel e lista
//!   │   📄 Documents   │ 📄 notes.txt  ...             Text Document  │
//!   │ 🗑 Trash         │                                                │
//!   ├ 3 items  1 item selected                                  [≡][▦] ┤ barra de estado
//! ```
//!
//! Os ícones vêm do tema (Win11-dark por padrão, `icons.rs`); sem ele, os desenhados
//! por código. As ações chamadas daqui ficam no `main.rs`.

use std::path::PathBuf;

use olwm_draw::file_icons::FileIcon;
use olwm_ui::{App, Color, Rect, Ui};

use crate::listing::{Entry, human_size, kind_label, user_dirs};
use crate::ops::items_label;
use crate::thumbs::is_picture;
use crate::{Confirm, Drag, Files, RibbonTab, ViewMode, kinds, trash};

// Cores do Explorador escuro (chapadas, sem degradê).
const BG: Color = Color::hex(0x191919);
const TAB_BAR: Color = Color::hex(0x1F1F1F);
const RIBBON: Color = Color::hex(0x2B2B2B);
const LINE: Color = Color::hex(0x3F3F3F);
const HOVER: Color = Color::hex(0x333333);
const SELECTED: Color = Color::hex(0x4D4D4D);
const SELECTED_HOVER: Color = Color::hex(0x5A5A5A);
const PRESSED: Color = Color::hex(0x555555);

// Medidas (pontos).
const TABS_H: f32 = 28.0;
const RIBBON_H: f32 = 88.0;
const ADDRESS_H: f32 = 40.0;
const STATUS_H: f32 = 26.0;
const NAV_W: f32 = 210.0;
const NAV_ROW_H: f32 = 26.0;
const HEADER_H: f32 = 26.0;
const ROW_H: f32 = 24.0;
const TEXT: f32 = 13.0;
const SMALL: f32 = 12.0;
const TILE_W: f32 = 104.0;
const TILE_H: f32 = 108.0;
const BIG_ICON: f32 = 64.0;
/// Quanto o mouse anda, com o botão apertado, até virar arrastar.
const DRAG_START: f32 = 6.0;

/// Um botão grande da faixa de opções.
struct RibbonButton {
    label: &'static str,
    icons: &'static [&'static str],
    enabled: bool,
}

/// Os botões de um grupo (com o nome embaixo) e quais deles foram clicados.
struct Group {
    title: &'static str,
    buttons: Vec<RibbonButton>,
}

impl Files {
    /// A janela inteira, em partes (cada uma no seu retângulo).
    pub(crate) fn layout(&mut self, ui: &mut Ui) {
        ui.fill_background(BG);
        let area = ui.area_rect();
        let top = area.y;
        let ribbon = Rect::new(area.x, top, area.w, TABS_H + RIBBON_H);
        let address = Rect::new(area.x, ribbon.y + ribbon.h, area.w, ADDRESS_H);
        let status = Rect::new(area.x, area.y + area.h - STATUS_H, area.w, STATUS_H);
        let body_y = address.y + address.h;
        let body_h = status.y - body_y;
        let nav = Rect::new(area.x, body_y, NAV_W, body_h);
        let content = Rect::new(area.x + NAV_W + 1.0, body_y, area.w - NAV_W - 1.0, body_h);
        ui.region(ribbon, |ui| self.ribbon(ui, ribbon));
        ui.region(address, |ui| self.address_bar(ui, address));
        ui.fill(Rect::new(area.x + NAV_W, body_y, 1.0, body_h), RIBBON);
        ui.region(nav, |ui| self.nav_pane(ui));
        ui.region(content, |ui| self.content(ui, content));
        ui.region(status, |ui| self.status_bar(ui, status));
    }

    // ---------------------------------------------------------------------
    // Ícones
    // ---------------------------------------------------------------------

    /// Um ícone do tema em `(x, y)` com `size` pontos; sem ele no tema, o desenhado.
    fn draw_icon(
        &mut self,
        ui: &mut Ui,
        names: &[&str],
        fallback: Option<FileIcon>,
        x: f32,
        y: f32,
        size: f32,
    ) {
        let px = (size * ui.scale() as f32).round() as u32;
        if let Some(pixmap) = self.icons.get(names, px) {
            ui.draw_image(pixmap, x, y);
        } else if let Some(icon) = fallback {
            ui.file_icon(icon, x, y, size);
        }
    }

    /// Os nomes de ícone de um item (ou de uma pasta qualquer do painel).
    fn icon_names(
        &self,
        path: &std::path::Path,
        is_dir: bool,
        name: &str,
        executable: bool,
    ) -> Vec<&'static str> {
        if is_dir {
            let trash = trash::trash_dir().join("files");
            kinds::folder_icons(path, &self.home, &trash, self.trash_full)
        } else {
            kinds::file_icons(name, executable)
        }
    }

    fn entry_icon(&mut self, ui: &mut Ui, entry: &Entry, x: f32, y: f32, size: f32) {
        let names = self.icon_names(&entry.path, entry.is_dir, &entry.name, entry.executable);
        let fallback = if entry.is_dir {
            FileIcon::Folder
        } else {
            FileIcon::File
        };
        self.draw_icon(ui, &names, Some(fallback), x, y, size);
    }

    // ---------------------------------------------------------------------
    // Faixa de opções (abas File, Home, View)
    // ---------------------------------------------------------------------

    fn ribbon(&mut self, ui: &mut Ui, r: Rect) {
        let c = ui.theme().colors.clone();
        ui.fill(Rect::new(r.x, r.y, r.w, TABS_H), TAB_BAR);
        let mut x = r.x;
        for tab in [RibbonTab::File, RibbonTab::Home, RibbonTab::View] {
            let label = tab.label();
            let w = ui.measure(label, TEXT).0 + 28.0;
            let tab_rect = Rect::new(x, r.y, w, TABS_H);
            let resp = ui.interact(ui.stable_id(label), tab_rect);
            let bg = match tab {
                // A aba File é azul, como no Windows.
                RibbonTab::File => Some(c.accent),
                _ if tab == self.ribbon_tab => Some(RIBBON),
                _ if resp.hovered => Some(HOVER),
                _ => None,
            };
            if let Some(bg) = bg {
                ui.fill(tab_rect, bg);
            }
            ui.draw_text_in(label, tab_rect, x + 14.0, TEXT, c.window_text);
            if resp.clicked {
                self.ribbon_tab = tab;
            }
            x += w;
        }
        let body = Rect::new(r.x, r.y + TABS_H, r.w, RIBBON_H);
        ui.fill(body, RIBBON);
        let groups = self.ribbon_groups();
        let clicked = self.draw_groups(ui, body, &groups);
        if let Some(label) = clicked {
            self.ribbon_clicked(ui, label);
        }
        if self.ribbon_tab == RibbonTab::View {
            self.view_options(ui, body);
        }
    }

    /// Os grupos da aba aberta (a lixeira tem os seus, como as "Recycle Bin Tools").
    fn ribbon_groups(&self) -> Vec<Group> {
        let has_selection = !self.selection.is_empty();
        let single = self.selection.len() == 1;
        let button = |label, icons, enabled| RibbonButton {
            label,
            icons,
            enabled,
        };
        match self.ribbon_tab {
            RibbonTab::File => vec![Group {
                title: "Window",
                buttons: vec![
                    button("New window", &["window-new", "folder-new"], true),
                    button("Open in terminal", &["utilities-terminal", "terminal"], true),
                ],
            }],
            RibbonTab::Home if self.in_trash() => vec![Group {
                title: "Manage",
                buttons: vec![
                    button("Restore", &["edit-undo", "document-revert"], has_selection),
                    button("Delete permanently", &["edit-delete"], has_selection),
                    button(
                        "Empty trash",
                        &["trash-empty", "user-trash", "edit-delete"],
                        !self.entries.is_empty(),
                    ),
                ],
            }],
            RibbonTab::Home => vec![
                Group {
                    title: "Clipboard",
                    buttons: vec![
                        button("Cut", &["edit-cut"], has_selection),
                        button("Copy", &["edit-copy"], has_selection),
                        button("Paste", &["edit-paste"], true),
                    ],
                },
                Group {
                    title: "Organize",
                    buttons: vec![
                        button("Delete", &["edit-delete"], has_selection),
                        button("Rename", &["edit-rename", "document-edit"], single),
                    ],
                },
                Group {
                    title: "New",
                    buttons: vec![button("New folder", &["folder-new"], true)],
                },
                Group {
                    title: "Open",
                    buttons: vec![
                        button("Open", &["document-open", "folder-open"], single),
                        button("Select all", &["edit-select-all"], !self.entries.is_empty()),
                    ],
                },
            ],
            RibbonTab::View => vec![Group {
                title: "Layout",
                buttons: vec![
                    button("Large icons", &["view-grid", "view-list-icons"], true),
                    button("Details", &["view-list-details", "view-list-text"], true),
                ],
            }],
        }
    }

    /// Desenha os grupos lado a lado, com o nome embaixo e uma linha entre eles.
    /// Devolve o botão clicado.
    fn draw_groups(&mut self, ui: &mut Ui, body: Rect, groups: &[Group]) -> Option<&'static str> {
        let c = ui.theme().colors.clone();
        let mut clicked = None;
        let mut x = body.x + 6.0;
        for group in groups {
            let start = x;
            for button in &group.buttons {
                let w = (ui.measure(button.label, SMALL).0 + 16.0).max(52.0);
                let rect = Rect::new(x, body.y + 4.0, w, 62.0);
                if self.ribbon_button(ui, button, rect) {
                    clicked = Some(button.label);
                }
                x += w + 2.0;
            }
            let group_w = x - start;
            let (title_w, _) = ui.measure(group.title, SMALL);
            let title_x = start + (group_w - title_w) / 2.0;
            ui.draw_text(
                group.title,
                title_x,
                body.y + RIBBON_H - 20.0,
                SMALL,
                c.text_dim,
                None,
            );
            ui.fill(Rect::new(x + 3.0, body.y + 6.0, 1.0, RIBBON_H - 12.0), LINE);
            x += 8.0;
        }
        clicked
    }

    /// Um botão grande: ícone de 32 em cima, o nome embaixo. Devolve se foi clicado.
    fn ribbon_button(&mut self, ui: &mut Ui, button: &RibbonButton, r: Rect) -> bool {
        let resp = ui.interact(ui.stable_id(button.label), r);
        let c = ui.theme().colors.clone();
        if button.enabled && resp.pressed {
            ui.fill(r, PRESSED);
        } else if button.enabled && resp.hovered {
            ui.fill(r, HOVER);
        }
        let icon_x = r.x + (r.w - 32.0) / 2.0;
        self.draw_icon(ui, button.icons, None, icon_x, r.y + 6.0, 32.0);
        let color = if button.enabled { c.window_text } else { c.text_dim };
        let (w, _) = ui.measure(button.label, SMALL);
        ui.draw_text(
            button.label,
            r.x + (r.w - w) / 2.0,
            r.y + 42.0,
            SMALL,
            color,
            None,
        );
        button.enabled && resp.clicked
    }

    fn ribbon_clicked(&mut self, ui: &mut Ui, label: &str) {
        match label {
            "New window" => self.new_window(),
            "Open in terminal" => self.open_terminal(),
            "Restore" => self.restore_selected(),
            "Delete permanently" | "Delete" => self.delete_selected(),
            "Empty trash" => self.confirm = Some(Confirm::EmptyTrash),
            "Cut" => self.copy(ui, true),
            "Copy" => self.copy(ui, false),
            "Paste" => self.paste(ui),
            "Rename" => self.start_rename(),
            "New folder" => self.new_folder(),
            "Open" => {
                if let Some(i) = self.main_index() {
                    self.open(i);
                }
            }
            "Select all" => self.selection.select_all(&self.names()),
            "Large icons" => self.view = ViewMode::Icons,
            "Details" => self.view = ViewMode::Details,
            _ => {}
        }
    }

    /// Aba View: marca o modo atual e a caixa "Hidden items" (grupo Show/hide).
    fn view_options(&mut self, ui: &mut Ui, body: Rect) {
        let c = ui.theme().colors.clone();
        // Os dois botões do grupo Layout: o do modo atual fica marcado embaixo.
        let large_w = (ui.measure("Large icons", SMALL).0 + 16.0).max(52.0);
        let details_w = (ui.measure("Details", SMALL).0 + 16.0).max(52.0);
        let (x, w) = match self.view {
            ViewMode::Icons => (body.x + 6.0, large_w),
            ViewMode::Details => (body.x + 6.0 + large_w + 2.0, details_w),
        };
        ui.fill(Rect::new(x, body.y + 64.0, w, 2.0), c.accent);
        // Show/hide, depois do grupo Layout.
        let group_x = body.x + 6.0 + large_w + details_w + 4.0 + 12.0;
        let saved = ui.cursor();
        ui.set_cursor(group_x, body.y + 10.0);
        let mut hidden = self.show_hidden;
        if ui.checkbox("Hidden items", &mut hidden).changed {
            self.show_hidden = hidden;
            self.reload();
        }
        ui.set_cursor(saved.0, saved.1);
        ui.draw_text(
            "Show/hide",
            group_x + 20.0,
            body.y + RIBBON_H - 20.0,
            SMALL,
            c.text_dim,
            None,
        );
    }

    // ---------------------------------------------------------------------
    // Endereço e busca
    // ---------------------------------------------------------------------

    fn address_bar(&mut self, ui: &mut Ui, r: Rect) {
        let mid = r.y + (r.h - 28.0) / 2.0;
        let can_back = !self.back.is_empty();
        let can_forward = !self.forward.is_empty();
        let can_up = self.current.parent().is_some();
        if self.nav_button(ui, "back", &["go-previous"], "\u{2190}", r.x + 6.0, mid, can_back) {
            self.go_back();
        }
        if self.nav_button(
            ui,
            "forward",
            &["go-next"],
            "\u{2192}",
            r.x + 36.0,
            mid,
            can_forward,
        ) {
            self.go_forward();
        }
        if self.nav_button(ui, "up", &["go-up"], "\u{2191}", r.x + 66.0, mid, can_up) {
            self.go_up();
        }
        let search_w = 240.0;
        let search = Rect::new(r.x + r.w - search_w - 8.0, mid - 2.0, search_w, 32.0);
        let address = Rect::new(r.x + 104.0, mid - 2.0, search.x - r.x - 112.0, 32.0);
        self.address_box(ui, address);
        self.search_box(ui, search);
    }

    /// Botão de ícone 28×28 (voltar, avançar, subir). Devolve se foi clicado.
    #[allow(clippy::too_many_arguments)]
    fn nav_button(
        &mut self,
        ui: &mut Ui,
        id: &str,
        icons: &[&str],
        text: &str,
        x: f32,
        y: f32,
        enabled: bool,
    ) -> bool {
        let r = Rect::new(x, y, 28.0, 28.0);
        let resp = ui.interact(ui.stable_id(id), r);
        if enabled && resp.hovered {
            ui.fill(r, HOVER);
        }
        let px = (16.0 * ui.scale() as f32).round() as u32;
        if enabled && let Some(pixmap) = self.icons.get(icons, px) {
            ui.draw_image(pixmap, x + 6.0, y + 6.0);
        } else {
            let c = ui.theme().colors.clone();
            let color = if enabled { c.window_text } else { LINE };
            ui.draw_text_in(text, r, x + 8.0, 15.0, color);
        }
        enabled && resp.clicked
    }

    /// O caminho em partes clicáveis (`Home › Documents › 2026`); clicar no espaço
    /// livre da caixa vira um campo para digitar o caminho.
    fn address_box(&mut self, ui: &mut Ui, r: Rect) {
        let c = ui.theme().colors.clone();
        if self.editing_address {
            let saved = ui.cursor();
            ui.set_cursor(r.x, r.y);
            ui.text_input_width("address", &mut self.address, "Address", r.w);
            ui.set_cursor(saved.0, saved.1);
            return;
        }
        ui.fill(r, BG);
        ui.stroke(r, 1.0, LINE);
        let current = self.current.clone();
        let names = self.icon_names(&current, true, "", false);
        self.draw_icon(ui, &names, Some(FileIcon::Folder), r.x + 8.0, r.y + 8.0, 16.0);
        let mut x = r.x + 32.0;
        let mut go = None;
        let mut on_part = false;
        let parts = self.breadcrumb();
        let last = parts.len().saturating_sub(1);
        for (index, (label, path)) in parts.into_iter().enumerate() {
            let (w, _) = ui.measure(&label, TEXT);
            let part = Rect::new(x, r.y + 3.0, w + 10.0, r.h - 6.0);
            let resp = ui.interact(ui.stable_id(&format!("crumb {}", path.display())), part);
            on_part |= resp.hovered;
            if resp.hovered {
                ui.fill(part, HOVER);
            }
            ui.draw_text_in(&label, part, x + 5.0, TEXT, c.window_text);
            if resp.clicked {
                go = Some(path);
            }
            x += w + 10.0;
            if index < last {
                ui.draw_text_in("\u{203A}", r, x + 2.0, TEXT, c.text_dim);
                x += 14.0;
            }
        }
        if let Some(path) = go {
            self.go(path);
            return;
        }
        // Clicar fora das partes: digitar o caminho.
        let resp = ui.interact(ui.stable_id("address box"), r);
        if resp.clicked && !on_part {
            self.editing_address = true;
            self.address = self.current.display().to_string();
            ui.focus_text("address");
        }
    }

    /// As partes do caminho: a pasta pessoal vira "Home"; fora dela, a raiz vira
    /// "File system".
    fn breadcrumb(&self) -> Vec<(String, PathBuf)> {
        let mut parts = Vec::new();
        let (root, root_label) = if self.current.starts_with(&self.home) {
            (self.home.clone(), "Home".to_string())
        } else {
            (PathBuf::from("/"), "File system".to_string())
        };
        if self.in_trash() {
            return vec![("Trash".to_string(), self.current.clone())];
        }
        parts.push((root_label, root.clone()));
        let mut path = root.clone();
        if let Ok(rest) = self.current.strip_prefix(&root) {
            for part in rest.components() {
                path = path.join(part);
                parts.push((part.as_os_str().to_string_lossy().into_owned(), path.clone()));
            }
        }
        parts
    }

    fn search_box(&mut self, ui: &mut Ui, r: Rect) {
        let folder = self.title();
        let saved = ui.cursor();
        ui.set_cursor(r.x, r.y);
        let before = self.filter.clone();
        ui.text_input_width("search", &mut self.filter, &format!("Search {folder}"), r.w);
        ui.set_cursor(saved.0, saved.1);
        if self.filter != before {
            self.reload();
        }
    }

    // ---------------------------------------------------------------------
    // Painel de navegação
    // ---------------------------------------------------------------------

    fn nav_pane(&mut self, ui: &mut Ui) {
        ui.space(6.0);
        self.nav_row(
            ui,
            "Quick access",
            self.home.clone(),
            &["user-bookmarks", "bookmarks"],
            0.0,
            false,
        );
        let mut places = vec![("Home".to_string(), self.home.clone())];
        places.extend(user_dirs(&self.home));
        for (label, path) in places {
            self.nav_row(ui, &label, path, &[], 18.0, true);
        }
        ui.space(10.0);
        self.nav_row(ui, "Trash", trash::trash_dir().join("files"), &[], 0.0, true);
        self.nav_row(ui, "File system", PathBuf::from("/"), &[], 0.0, true);
    }

    /// Uma linha do painel. `icons` vazio = o ícone da pasta. `selectable`: fica
    /// marcada quando é a pasta mostrada.
    fn nav_row(
        &mut self,
        ui: &mut Ui,
        label: &str,
        path: PathBuf,
        icons: &[&str],
        indent: f32,
        selectable: bool,
    ) {
        let r = ui.allocate_tight(0.0, NAV_ROW_H);
        let resp = ui.interact(ui.stable_id(&format!("nav {label}")), r);
        let selected = selectable && self.current == path;
        let bg = match (selected, resp.hovered) {
            (true, true) => Some(SELECTED_HOVER),
            (true, false) => Some(SELECTED),
            (false, true) => Some(HOVER),
            _ => None,
        };
        if let Some(bg) = bg {
            ui.fill(r, bg);
        }
        let names: Vec<&str> = if icons.is_empty() {
            self.icon_names(&path, true, "", false)
        } else {
            icons.to_vec()
        };
        let x = r.x + 10.0 + indent;
        self.draw_icon(ui, &names, Some(FileIcon::Folder), x, r.y + 5.0, 16.0);
        let color = ui.theme().colors.window_text;
        ui.draw_text_in(label, r, x + 24.0, TEXT, color);
        if resp.clicked {
            self.go(path.clone());
        }
        // Soltar itens arrastados aqui (na lixeira, apaga).
        if resp.hovered
            && let Some(drag) = self.drag.as_mut().filter(|d| d.moving)
        {
            drag.target = Some(path);
        }
    }

    // ---------------------------------------------------------------------
    // Lista
    // ---------------------------------------------------------------------

    fn content(&mut self, ui: &mut Ui, r: Rect) {
        self.confirm_bar(ui);
        if self.view == ViewMode::Details {
            self.details_header(ui);
        }
        let mut open = None;
        let mut over_item = false;
        ui.scroll_area("list", 0.0, |ui| {
            ui.space(2.0);
            let (index, hovered) = match self.view {
                ViewMode::Details => self.detail_rows(ui),
                ViewMode::Icons => self.icon_tiles(ui),
            };
            open = index;
            over_item = hovered;
        });
        // Clicar no espaço vazio da lista tira a escolha (como no Explorador).
        let in_list = ui.pointer().is_some_and(|p| r.contains(p));
        if in_list && !over_item && ui.input().pressed && self.drag.is_none() {
            self.selection.clear();
        }
        if let Some(i) = open {
            self.open(i);
        }
    }

    /// A pergunta antes de apagar de vez, numa faixa no alto da lista.
    fn confirm_bar(&mut self, ui: &mut Ui) {
        let Some(confirm) = self.confirm.clone() else {
            return;
        };
        let question = match &confirm {
            Confirm::EmptyTrash => format!("Empty the Trash ({})?", items_label(self.entries.len())),
            Confirm::DeleteForever(names) => format!("Permanently delete {}?", items_label(names.len())),
        };
        let bar = ui.allocate_tight(0.0, 44.0);
        ui.fill(bar, RIBBON);
        let saved = ui.cursor();
        ui.set_cursor(bar.x + 12.0, bar.y + 6.0);
        ui.row(|ui| {
            ui.label(&question);
            if ui.accent_button("Delete").clicked {
                self.confirmed();
            }
            if ui.button("Cancel").clicked {
                self.confirm = None;
            }
        });
        ui.set_cursor(saved.0, saved.1);
    }

    fn details_header(&mut self, ui: &mut Ui) {
        let header = ui.allocate_tight(0.0, HEADER_H);
        let dim = ui.theme().colors.text_dim;
        let cols = columns(header);
        let third = if self.in_trash() {
            "Original location"
        } else {
            "Type"
        };
        let labels = [
            ("Name", cols[0]),
            ("Date modified", cols[1]),
            (third, cols[2]),
            ("Size", cols[3]),
        ];
        for (i, (label, x)) in labels.into_iter().enumerate() {
            ui.draw_text_in(label, header, x, SMALL, dim);
            // A linha que separa as colunas.
            if i > 0 {
                ui.fill(Rect::new(x - 8.0, header.y + 4.0, 1.0, header.h - 8.0), LINE);
            }
        }
    }

    /// As linhas em detalhes. Devolve o item a abrir e se o mouse está sobre algum.
    fn detail_rows(&mut self, ui: &mut Ui) -> (Option<usize>, bool) {
        let mut open = None;
        let mut hovered = false;
        for i in 0..self.entries.len() {
            let r = ui.allocate_tight(0.0, ROW_H);
            let (index, over) = self.item_interaction(ui, i, r);
            open = open.or(index);
            hovered |= over;
            self.detail_row(ui, i, r);
        }
        (open, hovered)
    }

    fn detail_row(&mut self, ui: &mut Ui, i: usize, r: Rect) {
        let entry = self.entries[i].clone();
        let c = ui.theme().colors.clone();
        let cols = columns(r);
        self.entry_icon(ui, &entry, r.x + 8.0, r.y + (ROW_H - 16.0) / 2.0, 16.0);
        if self.renaming_index() == Some(i) {
            let width = cols[1] - r.x - 40.0;
            self.rename_field(ui, r.x + 28.0, r.y - 4.0, width);
        } else {
            let name_box = Rect::new(r.x, r.y, cols[1] - r.x - 12.0, r.h);
            ui.draw_text_in(&entry.name, name_box, cols[0], TEXT, c.window_text);
        }
        if let Some(time) = entry.modified {
            let date = chrono::DateTime::<chrono::Local>::from(time)
                .format("%d/%m/%Y %H:%M")
                .to_string();
            ui.draw_text_in(&date, r, cols[1], TEXT, c.text_dim);
        }
        let third = match self.origins.get(&entry.name) {
            Some(origin) => origin.parent().unwrap_or(origin).display().to_string(),
            None => kind_label(&entry),
        };
        let third_box = Rect::new(r.x, r.y, cols[3] - r.x - 12.0, r.h);
        ui.draw_text_in(&third, third_box, cols[2], TEXT, c.text_dim);
        if !entry.is_dir {
            // O tamanho encostado à direita, como no Explorador.
            let size = human_size(entry.size);
            let (w, _) = ui.measure(&size, TEXT);
            ui.draw_text_in(&size, r, r.x + r.w - w - 16.0, TEXT, c.text_dim);
        }
    }

    /// Os ícones grandes, em linhas que enchem a largura.
    fn icon_tiles(&mut self, ui: &mut Ui) -> (Option<usize>, bool) {
        let per_row = ((ui.available_width() / TILE_W) as usize).max(1);
        let mut open = None;
        let mut hovered = false;
        let mut first = 0;
        while first < self.entries.len() {
            let line = ui.allocate_tight(0.0, TILE_H);
            let last = (first + per_row).min(self.entries.len());
            for i in first..last {
                let x = line.x + 4.0 + (i - first) as f32 * TILE_W;
                let tile = Rect::new(x, line.y, TILE_W - 4.0, TILE_H - 4.0);
                let (index, over) = self.item_interaction(ui, i, tile);
                open = open.or(index);
                hovered |= over;
                self.icon_tile(ui, i, tile);
            }
            first = last;
        }
        (open, hovered)
    }

    fn icon_tile(&mut self, ui: &mut Ui, i: usize, r: Rect) {
        let entry = self.entries[i].clone();
        let scale = ui.scale() as f32;
        let thumb_px = (BIG_ICON * scale).round() as u32;
        let picture = !entry.is_dir && is_picture(&entry.path);
        let thumb = if picture {
            self.thumbs.get(&entry.path, thumb_px)
        } else {
            None
        };
        match thumb {
            Some(pm) => {
                let (w, h) = (pm.width() as f32 / scale, pm.height() as f32 / scale);
                let x = r.x + (r.w - w) / 2.0;
                let y = r.y + 6.0 + (BIG_ICON - h) / 2.0;
                ui.draw_image(pm, x, y);
            }
            None => self.entry_icon(ui, &entry, r.x + (r.w - BIG_ICON) / 2.0, r.y + 6.0, BIG_ICON),
        }
        if self.renaming_index() == Some(i) {
            self.rename_field(ui, r.x, r.y + BIG_ICON + 6.0, r.w);
            return;
        }
        let color = ui.theme().colors.window_text;
        let (text_w, _) = ui.measure(&entry.name, SMALL);
        let max_w = r.w - 8.0;
        let x = r.x + 4.0 + ((max_w - text_w) / 2.0).max(0.0);
        ui.draw_text(&entry.name, x, r.y + BIG_ICON + 14.0, SMALL, color, Some(max_w));
    }

    /// Clique, Ctrl/Shift+clique, duplo clique, começo do arrastar e alvo de soltar de
    /// um item (linha ou ícone), com o fundo dele. Devolve o índice se for para abrir
    /// e se o mouse está em cima.
    fn item_interaction(&mut self, ui: &mut Ui, i: usize, r: Rect) -> (Option<usize>, bool) {
        let entry = self.entries[i].clone();
        let id = olwm_ui::widgets::id_from(&entry.name);
        let resp = ui.interact(id, r);
        let (ctrl, shift) = (ui.input().ctrl, ui.input().shift);
        let names = self.names();

        // Apertar já escolhe (para arrastar o que está escolhido).
        if resp.hovered && ui.input().pressed {
            if ctrl || shift {
                self.selection.click(&names, &entry.name, ctrl, shift);
            } else if !self.selection.contains(&entry.name) {
                self.selection.set(&entry.name);
            }
            if let Some(start) = ui.input().pointer {
                let names = self.selection.names_in(&names);
                self.drag = Some(Drag {
                    names,
                    start,
                    moving: false,
                    target: None,
                });
            }
        }
        let dragging = self.drag.as_ref().filter(|d| d.moving);
        // Soltar sem arrastar, sem Ctrl/Shift: fica só este (como no Explorador).
        if resp.clicked && !ctrl && !shift && dragging.is_none() {
            self.selection.set(&entry.name);
        }
        let is_target =
            dragging.is_some_and(|d| resp.hovered && entry.is_dir && !d.names.contains(&entry.name));
        if is_target && let Some(drag) = self.drag.as_mut() {
            drag.target = Some(entry.path.clone());
        }

        let selected = self.selection.contains(&entry.name);
        let accent = ui.theme().colors.accent;
        if is_target {
            ui.fill(r, HOVER);
            ui.stroke(r, 1.0, accent);
        } else if selected && resp.hovered {
            ui.fill(r, SELECTED_HOVER);
        } else if selected {
            ui.fill(r, SELECTED);
        } else if resp.hovered {
            ui.fill(r, HOVER);
        }
        (resp.double_clicked.then_some(i), resp.hovered)
    }

    fn renaming_index(&self) -> Option<usize> {
        self.renaming.as_ref().map(|(index, _, _)| *index)
    }

    /// O campo de renomear, desenhado por cima do nome (sem ocupar espaço no layout).
    fn rename_field(&mut self, ui: &mut Ui, x: f32, y: f32, width: f32) {
        let Some((_, name, focused)) = self.renaming.as_mut() else {
            return;
        };
        if !*focused {
            ui.focus_text("rename");
            *focused = true;
        }
        let saved = ui.cursor();
        ui.set_cursor(x, y);
        ui.text_input_width("rename", name, "Name", width);
        ui.set_cursor(saved.0, saved.1);
    }

    // ---------------------------------------------------------------------
    // Barra de estado
    // ---------------------------------------------------------------------

    /// Embaixo: quantos itens, quantos escolhidos (e o tamanho deles), o recado da
    /// última ação; à direita, os dois modos de exibição.
    fn status_bar(&mut self, ui: &mut Ui, r: Rect) {
        let c = ui.theme().colors.clone();
        let mut text = items_label(self.entries.len());
        if !self.selection.is_empty() {
            let chosen = self.selected_entries();
            let bytes: u64 = chosen.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
            let selected = items_label(chosen.len()).replace("item", "item selected");
            text.push_str(&format!("      {selected}"));
            if bytes > 0 {
                text.push_str(&format!("  {}", human_size(bytes)));
            }
        }
        if let Some(job) = &self.job {
            text = job.label.clone();
        } else if let Some(message) = &self.message {
            text = message.clone();
        }
        ui.draw_text_in(&text, r, r.x + 12.0, SMALL, c.window_text);
        let views = [
            (
                ViewMode::Details,
                &["view-list-details", "view-list-text"][..],
                "\u{2261}",
            ),
            (ViewMode::Icons, &["view-grid", "view-list-icons"][..], "\u{25A6}"),
        ];
        let mut x = r.x + r.w - 2.0 * 26.0 - 8.0;
        for (mode, icons, text) in views {
            let button = Rect::new(x, r.y + 1.0, 24.0, 24.0);
            let resp = ui.interact(ui.stable_id(&format!("view {text}")), button);
            if self.view == mode {
                ui.stroke(button, 1.0, c.accent);
            } else if resp.hovered {
                ui.fill(button, HOVER);
            }
            let px = (16.0 * ui.scale() as f32).round() as u32;
            match self.icons.get(icons, px) {
                Some(pixmap) => ui.draw_image(pixmap, x + 4.0, r.y + 5.0),
                None => ui.draw_text_in(text, button, x + 7.0, TEXT, c.window_text),
            }
            if resp.clicked {
                self.view = mode;
            }
            x += 26.0;
        }
    }

    // ---------------------------------------------------------------------
    // Arrastar
    // ---------------------------------------------------------------------

    /// Começo do quadro: o arrastar começa depois de o mouse andar um pouco; o alvo é
    /// achado de novo a cada quadro (quem estiver sob o mouse).
    pub(crate) fn update_drag(&mut self, ui: &Ui) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        drag.target = None;
        if let Some((x, y)) = ui.input().pointer {
            let moved = (x - drag.start.0).abs().max((y - drag.start.1).abs());
            if moved > DRAG_START && ui.input().button_down {
                drag.moving = true;
            }
        }
    }

    /// Fim do quadro: soltou em cima de uma pasta → move (Ctrl: copia). Enquanto
    /// arrasta, mostra o que vai acontecer ao lado do mouse.
    pub(crate) fn finish_drag(&mut self, ui: &mut Ui) {
        let Some(drag) = &self.drag else {
            return;
        };
        let copy = ui.input().ctrl;
        if ui.input().released || !ui.input().button_down {
            let drag = self.drag.take();
            if let Some(Drag {
                names,
                moving: true,
                target: Some(target),
                ..
            }) = drag
            {
                self.dropped(&names, target, copy);
            }
            return;
        }
        if !drag.moving {
            return;
        }
        let label = match &drag.target {
            Some(target) => {
                let verb = if copy { "Copy" } else { "Move" };
                let place = target.file_name().map(|n| n.to_string_lossy().to_string());
                format!(
                    "{verb} to {}",
                    place.unwrap_or_else(|| target.display().to_string())
                )
            }
            None => items_label(drag.names.len()),
        };
        if let Some((x, y)) = ui.pointer() {
            let (w, _) = ui.measure(&label, SMALL);
            let r = Rect::new(x + 14.0, y + 14.0, w + 16.0, 24.0);
            let c = ui.theme().colors.clone();
            ui.fill(r, RIBBON);
            ui.stroke(r, 1.0, LINE);
            ui.draw_text_in(&label, r, r.x + 8.0, SMALL, c.window_text);
        }
    }
}

/// Onde começa cada coluna (nome, data, tipo, tamanho) numa linha.
fn columns(r: Rect) -> [f32; 4] {
    [r.x + 30.0, r.x + r.w * 0.46, r.x + r.w * 0.66, r.x + r.w * 0.86]
}
