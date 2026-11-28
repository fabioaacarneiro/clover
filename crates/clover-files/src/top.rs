//! O alto da janela, como no Explorador do Windows 10 escuro:
//!
//! ```text
//!   File │ Home │ View                                           ⌄   abas da faixa de opções
//!   [ Cut  Copy  Paste │ Delete  Rename │ New folder ... ]          a faixa (só se aberta)
//!   ← → ↑  │ 🖥 › This PC                         ↻ │ 🔍 Search This PC   endereço e busca
//!   [🖥 This PC] [📄 Documents ×] +                                     abas de pastas
//! ```
//!
//! A faixa começa recolhida (o padrão do Windows): clicar numa aba abre a faixa, e ela
//! fecha depois de usar um botão; a setinha à direita deixa a faixa sempre aberta.

use std::path::{Path, PathBuf};

use clover_draw::file_icons::FileIcon;
use clover_ui::{App, Color, MouseButton, Rect, Ui};

use crate::view::{
    BG_NAV, HOVER, LINE, PRESSED, SMALL, TEXT, draw_chevron_down, draw_chevron_right, draw_magnifier,
};
use crate::{Confirm, Files, Ribbon, RibbonTab, ViewMode, places, trash};

// Medidas (pontos).
const RIBBON_TABS_H: f32 = 24.0;
const RIBBON_H: f32 = 88.0;
const ADDRESS_H: f32 = 44.0;
const FOLDER_TABS_H: f32 = 34.0;
const BOX_H: f32 = 30.0;

// Cores.
const BLACK: Color = Color::hex(0x000000);
const RIBBON_BG: Color = Color::hex(0x2B2B2B);
const BOX_BORDER: Color = Color::hex(0x535353);
const BOX_BORDER_HOVER: Color = Color::hex(0x7A7A7A);
const TAB_IDLE: Color = Color::hex(0x2B2B2B);
const TAB_HOVER: Color = Color::hex(0x3A3A3A);
const DISABLED: Color = Color::hex(0x5D5D5D);

/// Um botão grande da faixa de opções.
struct RibbonButton {
    label: &'static str,
    icons: &'static [&'static str],
    enabled: bool,
}

/// Os botões de um grupo (com o nome embaixo).
struct Group {
    title: &'static str,
    buttons: Vec<RibbonButton>,
}

/// O que um clique na linha de abas de pastas pede.
enum TabAction {
    Switch(usize),
    Close(usize),
    New,
}

impl Files {
    /// A altura do alto da janela (muda quando a faixa abre).
    pub(crate) fn top_height(&self) -> f32 {
        let ribbon = match self.ribbon {
            Ribbon::Collapsed => 0.0,
            Ribbon::Peek | Ribbon::Pinned => RIBBON_H,
        };
        RIBBON_TABS_H + ribbon + ADDRESS_H + FOLDER_TABS_H
    }

    /// Desenha o alto inteiro em `r` (a largura da janela, `top_height` de altura).
    pub(crate) fn top(&mut self, ui: &mut Ui, r: Rect) {
        let mut y = r.y;
        let tabs = Rect::new(r.x, y, r.w, RIBBON_TABS_H);
        ui.region(tabs, |ui| self.ribbon_tabs(ui, tabs));
        y += RIBBON_TABS_H;
        if self.ribbon != Ribbon::Collapsed {
            let body = Rect::new(r.x, y, r.w, RIBBON_H);
            ui.region(body, |ui| self.ribbon_body(ui, body));
            y += RIBBON_H;
        }
        let address = Rect::new(r.x, y, r.w, ADDRESS_H);
        ui.region(address, |ui| self.address_bar(ui, address));
        y += ADDRESS_H;
        let folder_tabs = Rect::new(r.x, y, r.w, FOLDER_TABS_H);
        ui.region(folder_tabs, |ui| self.folder_tabs(ui, folder_tabs));
    }

    // ---------------------------------------------------------------------
    // Faixa de opções
    // ---------------------------------------------------------------------

    /// As abas da faixa: Home vira Computer em This PC e Quick access.
    fn ribbon_tab_list(&self) -> [RibbonTab; 3] {
        let middle = if self.in_virtual() {
            RibbonTab::Computer
        } else {
            RibbonTab::Home
        };
        [RibbonTab::File, middle, RibbonTab::View]
    }

    fn ribbon_tabs(&mut self, ui: &mut Ui, r: Rect) {
        let c = ui.theme().colors.clone();
        ui.fill(r, BLACK);
        // Trocou de lugar com a aba do meio aberta: a do meio do lugar novo.
        let list = self.ribbon_tab_list();
        if !list.contains(&self.ribbon_tab) {
            self.ribbon_tab = list[1];
        }
        let mut x = r.x;
        for tab in list {
            let label = tab.label();
            let w = ui.measure(label, TEXT).0 + 28.0;
            let tab_rect = Rect::new(x, r.y, w, r.h);
            let resp = ui.interact(ui.stable_id(label), tab_rect);
            let open = self.ribbon != Ribbon::Collapsed && tab == self.ribbon_tab;
            let bg = match tab {
                // A aba File é da cor de destaque, como no Windows.
                RibbonTab::File => Some(c.accent),
                _ if open => Some(RIBBON_BG),
                _ if resp.hovered => Some(HOVER),
                _ => None,
            };
            if let Some(bg) = bg {
                ui.fill(tab_rect, bg);
            }
            ui.draw_text_in(label, tab_rect, x + 14.0, TEXT, c.window_text);
            if resp.clicked {
                self.ribbon_tab_clicked(tab);
            }
            x += w;
        }
        // A setinha da direita: deixa a faixa sempre aberta (ou recolhe de novo).
        let toggle = Rect::new(r.x + r.w - 32.0, r.y, 32.0, r.h);
        let resp = ui.interact(ui.stable_id("ribbon toggle"), toggle);
        if resp.hovered {
            ui.fill(toggle, HOVER);
        }
        draw_chevron_down(ui, toggle.x + 12.0, toggle.y + 10.0, c.window_text);
        if resp.clicked {
            self.ribbon = match self.ribbon {
                Ribbon::Pinned => Ribbon::Collapsed,
                _ => Ribbon::Pinned,
            };
        }
    }

    /// Clicar numa aba: com a faixa recolhida, ela abre por um momento; clicar de novo
    /// na aba aberta recolhe.
    fn ribbon_tab_clicked(&mut self, tab: RibbonTab) {
        let same = tab == self.ribbon_tab;
        self.ribbon_tab = tab;
        self.ribbon = match self.ribbon {
            Ribbon::Collapsed => Ribbon::Peek,
            Ribbon::Peek if same => Ribbon::Collapsed,
            other => other,
        };
    }

    fn ribbon_body(&mut self, ui: &mut Ui, r: Rect) {
        ui.fill(r, RIBBON_BG);
        let groups = self.ribbon_groups();
        let clicked = self.draw_groups(ui, r, &groups);
        if let Some(label) = clicked {
            self.ribbon_clicked(ui, label);
            // Aberta só por um momento: fecha depois de usar.
            if self.ribbon == Ribbon::Peek {
                self.ribbon = Ribbon::Collapsed;
            }
        }
        if self.ribbon_tab == RibbonTab::View {
            self.view_options(ui, r);
        }
    }

    /// Os grupos da aba aberta (a lixeira tem os seus, como as "Recycle Bin Tools").
    fn ribbon_groups(&self) -> Vec<Group> {
        let has_selection = !self.selection.is_empty();
        let single = self.selection.len() == 1;
        let real_folder = !self.in_virtual();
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
                    button("New tab", &["tab-new", "folder-new"], true),
                    button(
                        "Open in terminal",
                        &["utilities-terminal", "terminal"],
                        real_folder,
                    ),
                ],
            }],
            RibbonTab::Computer => vec![
                Group {
                    title: "Location",
                    buttons: vec![
                        button("Open", &["document-open", "folder-open"], single),
                        button("Pin to Quick access", &["pin", "bookmark-new"], has_selection),
                    ],
                },
                Group {
                    title: "System",
                    buttons: vec![
                        button(
                            "Open Settings",
                            &["preferences-system", "systemsettings", "preferences-desktop"],
                            true,
                        ),
                        button(
                            "Apps & features",
                            &["system-software-install", "applications-other"],
                            true,
                        ),
                    ],
                },
            ],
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
                        button("Pin to Quick access", &["pin", "bookmark-new"], true),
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
            "New tab" => self.new_tab(self.current.clone()),
            "Open in terminal" => self.open_terminal(),
            "Open Settings" => self.run_program("clover-settings"),
            "Apps & features" => self.run_program("clover-appcenter"),
            "Pin to Quick access" => self.toggle_pin(),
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

    /// Abre um programa do clover (Configurações, central de apps).
    fn run_program(&mut self, program: &str) {
        if let Err(e) = std::process::Command::new(program).spawn() {
            self.message = Some(format!("Cannot open {program}: {e}"));
        }
    }

    // ---------------------------------------------------------------------
    // Endereço e busca
    // ---------------------------------------------------------------------

    fn address_bar(&mut self, ui: &mut Ui, r: Rect) {
        ui.fill(r, BG_NAV);
        let mid = r.y + (r.h - 28.0) / 2.0;
        let can_back = !self.back.is_empty();
        let can_forward = !self.forward.is_empty();
        let can_up = places::parent(&self.current, &self.home).is_some();
        if nav_button(ui, "back", "\u{2190}", r.x + 6.0, mid, can_back) {
            self.go_back();
        }
        if nav_button(ui, "forward", "\u{2192}", r.x + 36.0, mid, can_forward) {
            self.go_forward();
        }
        if nav_button(ui, "up", "\u{2191}", r.x + 66.0, mid, can_up) {
            self.go_up();
        }
        let box_y = r.y + (r.h - BOX_H) / 2.0;
        let search_w = (r.w * 0.28).clamp(160.0, 280.0);
        let search = Rect::new(r.x + r.w - search_w - 10.0, box_y, search_w, BOX_H);
        let address = Rect::new(r.x + 102.0, box_y, search.x - r.x - 112.0, BOX_H);
        self.address_box(ui, address);
        self.search_box(ui, search);
    }

    /// O caminho em partes clicáveis (`› Home › Documents`) e o botão de recarregar;
    /// clicar no espaço livre da caixa (ou Ctrl+L) vira um campo para digitar.
    fn address_box(&mut self, ui: &mut Ui, r: Rect) {
        let c = ui.theme().colors.clone();
        let box_resp = ui.interact(ui.stable_id("address box"), r);
        let border = if self.editing_address {
            c.accent
        } else if box_resp.hovered {
            BOX_BORDER_HOVER
        } else {
            BOX_BORDER
        };
        ui.fill(r, BG_NAV);
        ui.stroke(r, 1.0, border);
        let current = self.current.clone();
        let icons = self.place_icons(&current);
        self.draw_icon(ui, &icons, Some(FileIcon::Folder), r.x + 6.0, r.y + 7.0, 16.0);
        if self.editing_address {
            let saved = ui.cursor();
            ui.set_cursor(r.x + 24.0, r.y - 1.0);
            ui.text_input_frameless("address", &mut self.address, "Address", r.w - 30.0);
            ui.set_cursor(saved.0, saved.1);
            return;
        }
        // O botão de recarregar, na ponta direita da caixa.
        let refresh = Rect::new(r.x + r.w - 30.0, r.y + 1.0, 29.0, r.h - 2.0);
        let refresh_resp = ui.interact(ui.stable_id("refresh"), refresh);
        if refresh_resp.hovered {
            ui.fill(refresh, HOVER);
        }
        ui.draw_text_in("\u{21BB}", refresh, refresh.x + 8.0, TEXT, c.window_text);
        if refresh_resp.clicked {
            self.reload();
            return;
        }
        let mut x = r.x + 28.0;
        let mut go = None;
        let mut on_part = refresh_resp.hovered;
        for (label, path) in self.breadcrumb() {
            draw_chevron_right(ui, x, r.y + 11.0, c.text_dim);
            x += 12.0;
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
            x += w + 12.0;
        }
        if let Some(path) = go {
            self.go(path);
            return;
        }
        // Clicar fora das partes: digitar o caminho.
        if box_resp.clicked && !on_part {
            self.editing_address = true;
            self.address = self.address_text();
            ui.focus_text("address");
        }
    }

    fn breadcrumb(&self) -> Vec<(String, PathBuf)> {
        places::breadcrumb(&self.current, &self.home, &trash::trash_dir().join("files"))
    }

    /// A busca: uma lupa e o campo ("Search Documents"); filtra a lista pelo nome.
    fn search_box(&mut self, ui: &mut Ui, r: Rect) {
        let focused = ui.typing() && !self.editing_address && self.renaming.is_none();
        let c = ui.theme().colors.clone();
        ui.fill(r, BG_NAV);
        ui.stroke(r, 1.0, if focused { c.accent } else { BOX_BORDER });
        draw_magnifier(ui, r.x + 10.0, r.y + 8.0, c.text_dim);
        let folder = self.title();
        let saved = ui.cursor();
        ui.set_cursor(r.x + 22.0, r.y - 1.0);
        let before = self.filter.clone();
        ui.text_input_frameless(
            "search",
            &mut self.filter,
            &format!("Search {folder}"),
            r.w - 26.0,
        );
        ui.set_cursor(saved.0, saved.1);
        if self.filter != before {
            self.reload();
        }
    }

    // ---------------------------------------------------------------------
    // Abas de pastas
    // ---------------------------------------------------------------------

    fn folder_tabs(&mut self, ui: &mut Ui, r: Rect) {
        ui.fill(r, BLACK);
        let mut x = r.x + 6.0;
        let mut action = None;
        for index in 0..self.tabs.len() {
            let place = self.tab_place(index);
            let title = places::title_of(&place, &self.home, &trash::trash_dir().join("files"));
            let w = (ui.measure(&title, TEXT).0 + 60.0).clamp(110.0, 220.0);
            let tab = Rect::new(x, r.y + 4.0, w, r.h - 5.0);
            if let Some(chosen) = self.folder_tab(ui, index, &place, &title, tab) {
                action = Some(chosen);
            }
            x += w + 2.0;
        }
        // O "+": uma aba nova no mesmo lugar.
        let plus = Rect::new(x + 2.0, r.y + 4.0, 28.0, r.h - 5.0);
        let resp = ui.interact(ui.stable_id("new tab"), plus);
        if resp.hovered {
            ui.fill(plus, TAB_HOVER);
        }
        let color = ui.theme().colors.window_text;
        ui.draw_text_in("+", plus, plus.x + 9.0, 18.0, color);
        if resp.clicked {
            action = Some(TabAction::New);
        }
        match action {
            Some(TabAction::Switch(index)) => self.switch_tab(index),
            Some(TabAction::Close(index)) => self.close_tab(index),
            Some(TabAction::New) => self.new_tab(self.current.clone()),
            None => {}
        }
    }

    /// Uma aba: ícone, nome e o "×" (na aberta e com o mouse em cima). O botão do
    /// meio também fecha. Arrastar itens para cima de uma aba move para a pasta dela.
    fn folder_tab(
        &mut self,
        ui: &mut Ui,
        index: usize,
        place: &Path,
        title: &str,
        r: Rect,
    ) -> Option<TabAction> {
        let c = ui.theme().colors.clone();
        let resp = ui.interact(ui.stable_id(&format!("folder tab {index}")), r);
        let active = index == self.active_tab;
        let bg = if active {
            BG_NAV
        } else if resp.hovered {
            TAB_HOVER
        } else {
            TAB_IDLE
        };
        ui.fill(r, bg);
        let icons = self.place_icons(place);
        self.draw_icon(
            ui,
            &icons,
            Some(FileIcon::Folder),
            r.x + 8.0,
            r.y + (r.h - 16.0) / 2.0,
            16.0,
        );
        let text_box = Rect::new(r.x, r.y, r.w - 26.0, r.h);
        let color = if active { c.window_text } else { c.text_dim };
        ui.draw_text_in(title, text_box, r.x + 30.0, TEXT, color);

        let mut close_clicked = false;
        if self.tabs.len() > 1 && (active || resp.hovered) {
            let close = Rect::new(r.x + r.w - 24.0, r.y + (r.h - 20.0) / 2.0, 20.0, 20.0);
            let close_resp = ui.interact(ui.stable_id(&format!("close tab {index}")), close);
            if close_resp.hovered {
                ui.fill(close, HOVER);
            }
            ui.draw_text_in("\u{00D7}", close, close.x + 5.0, TEXT, c.window_text);
            close_clicked = close_resp.clicked;
        }
        let middle_click = resp.hovered
            && ui
                .input()
                .buttons
                .iter()
                .any(|b| b.button == MouseButton::Middle && b.pressed);
        // Soltar itens arrastados aqui: vão para a pasta da aba.
        if resp.hovered
            && !places::is_virtual(place)
            && let Some(drag) = self.drag.as_mut().filter(|d| d.moving)
        {
            drag.target = Some(place.to_path_buf());
            ui.stroke(r, 1.0, c.accent);
        }
        if (close_clicked || middle_click) && self.tabs.len() > 1 {
            Some(TabAction::Close(index))
        } else if resp.clicked {
            Some(TabAction::Switch(index))
        } else {
            None
        }
    }
}

/// Botão de seta 28×28 (voltar, avançar, subir). Devolve se foi clicado.
fn nav_button(ui: &mut Ui, id: &str, arrow: &str, x: f32, y: f32, enabled: bool) -> bool {
    let r = Rect::new(x, y, 28.0, 28.0);
    let resp = ui.interact(ui.stable_id(id), r);
    if enabled && resp.hovered {
        ui.fill(r, HOVER);
    }
    let c = ui.theme().colors.clone();
    let color = if enabled { c.window_text } else { DISABLED };
    ui.draw_text_in(arrow, r, x + 7.0, 16.0, color);
    enabled && resp.clicked
}
