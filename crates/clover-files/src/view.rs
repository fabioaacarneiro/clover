//! O desenho do gerenciador de arquivos, como o Explorador do Windows 10 no modo
//! escuro:
//!
//! ```text
//!   ┌ File │ Home │ View ──────────────────────────────────────────┐ alto (top.rs)
//!   │ ← → ↑ │ 🖥 › Home › Documents              ↻ │ 🔍 Search ...  │
//!   │ [📄 Documents] [⬇ Downloads] +                                │
//!   ├ ★ Quick access   │ Name          Date modified   Type    Size ┤
//!   │   🖥 Desktop  📌 │ 📁 Projects   17/11/2026 ...  File folder  │ painel (nav.rs)
//!   │ 🖥 This PC       │ 📄 notes.txt  ...             Text Document│ e lista (aqui)
//!   │ 🗑 Trash         │                                            │
//!   ├ 3 items │ 1 item selected │                            [≡][▦] ┤ barra de estado
//! ```
//!
//! This PC e Quick access são desenhados no `pc_view.rs`. Os ícones vêm do tema
//! (Win11-dark por padrão, `icons.rs`); sem ele, os desenhados por código. As ações
//! chamadas daqui ficam no `main.rs`.

use std::path::Path;

use clover_draw::file_icons::FileIcon;
use clover_ui::{Color, Rect, Ui};

use crate::listing::{Entry, human_size, kind_label};
use crate::ops::items_label;
use crate::thumbs::is_picture;
use crate::{Confirm, Drag, Files, Ribbon, ViewMode, kinds, places, trash};

// Cores do Explorador escuro (chapadas, sem degradê).
/// Fundo da lista.
pub(crate) const BG: Color = Color::hex(0x202020);
/// Fundo do painel da esquerda, da barra de endereço e da aba aberta.
pub(crate) const BG_NAV: Color = Color::hex(0x191919);
pub(crate) const LINE: Color = Color::hex(0x2B2B2B);
pub(crate) const HOVER: Color = Color::hex(0x333333);
const SELECTED: Color = Color::hex(0x4D4D4D);
const SELECTED_HOVER: Color = Color::hex(0x5A5A5A);
pub(crate) const PRESSED: Color = Color::hex(0x555555);
const STATUS_BG: Color = Color::hex(0x2B2B2B);
const HEADER_LINE: Color = Color::hex(0x3F3F3F);

// Medidas (pontos).
const STATUS_H: f32 = 24.0;
const NAV_W: f32 = 210.0;
const HEADER_H: f32 = 26.0;
const ROW_H: f32 = 24.0;
pub(crate) const TEXT: f32 = 13.0;
pub(crate) const SMALL: f32 = 12.0;
const TILE_W: f32 = 104.0;
const TILE_H: f32 = 108.0;
const BIG_ICON: f32 = 64.0;
/// Quanto o mouse anda, com o botão apertado, até virar arrastar.
const DRAG_START: f32 = 6.0;

impl Files {
    /// A janela inteira, em partes (cada uma no seu retângulo).
    pub(crate) fn layout(&mut self, ui: &mut Ui) {
        ui.fill_background(BG);
        let area = ui.area_rect();
        let top = Rect::new(area.x, area.y, area.w, self.top_height());
        let status = Rect::new(area.x, area.y + area.h - STATUS_H, area.w, STATUS_H);
        let body_y = top.y + top.h;
        let body_h = status.y - body_y;
        let nav = Rect::new(area.x, body_y, NAV_W, body_h);
        let content = Rect::new(area.x + NAV_W + 1.0, body_y, area.w - NAV_W - 1.0, body_h);
        // A faixa aberta por um momento fecha ao clicar no resto da janela.
        let pressed_below = ui.input().pressed && ui.pointer().is_some_and(|p| p.1 >= body_y);
        if self.ribbon == Ribbon::Peek && pressed_below {
            self.ribbon = Ribbon::Collapsed;
        }
        self.top(ui, top);
        ui.fill(Rect::new(area.x + NAV_W, body_y, 1.0, body_h), LINE);
        ui.region(nav, |ui| self.nav_pane(ui, nav));
        ui.region(content, |ui| self.content(ui, content));
        ui.region(status, |ui| self.status_bar(ui, status));
    }

    // ---------------------------------------------------------------------
    // Ícones
    // ---------------------------------------------------------------------

    /// Os ícones de um lugar qualquer (painel, abas, endereço): This PC, Quick
    /// access, um disco ou uma pasta.
    pub(crate) fn place_icons(&self, path: &Path) -> Vec<&'static str> {
        if path == places::this_pc() {
            return vec!["computer", "user-desktop"];
        }
        if path == places::quick_access() {
            return vec!["user-bookmarks", "bookmarks"];
        }
        if let Some(drive) = self.drives.at(path) {
            return kinds::drive_icons(drive.kind, path);
        }
        self.icon_names(path, true, "", false)
    }

    /// Um ícone do tema em `(x, y)` com `size` pontos; sem ele no tema, o desenhado.
    pub(crate) fn draw_icon(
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
    fn icon_names(&self, path: &Path, is_dir: bool, name: &str, executable: bool) -> Vec<&'static str> {
        if is_dir {
            let trash = trash::trash_dir().join("files");
            kinds::folder_icons(path, &self.home, &trash, self.trash_full)
        } else {
            kinds::file_icons(name, executable)
        }
    }

    pub(crate) fn entry_icon(&mut self, ui: &mut Ui, entry: &Entry, x: f32, y: f32, size: f32) {
        let names = self.icon_names(&entry.path, entry.is_dir, &entry.name, entry.executable);
        let fallback = if entry.is_dir {
            FileIcon::Folder
        } else {
            FileIcon::File
        };
        self.draw_icon(ui, &names, Some(fallback), x, y, size);
    }

    // ---------------------------------------------------------------------
    // Lista
    // ---------------------------------------------------------------------

    fn content(&mut self, ui: &mut Ui, r: Rect) {
        self.confirm_bar(ui);
        if self.view == ViewMode::Details && !self.in_virtual() {
            self.details_header(ui);
        }
        let mut open = None;
        let mut over_item = false;
        let in_place = self.in_virtual();
        ui.scroll_area("list", 0.0, |ui| {
            ui.space(2.0);
            let (index, hovered) = match self.view {
                _ if in_place => self.place_page(ui),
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
        ui.fill(bar, LINE);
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
                ui.fill(
                    Rect::new(x - 8.0, header.y + 4.0, 1.0, header.h - 8.0),
                    HEADER_LINE,
                );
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
    pub(crate) fn item_interaction(&mut self, ui: &mut Ui, i: usize, r: Rect) -> (Option<usize>, bool) {
        let entry = self.entries[i].clone();
        let id = clover_ui::widgets::id_from(&entry.name);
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

    /// Embaixo: `12 items │ 1 item selected 3 KB │` (ou o recado da última ação); à
    /// direita, os dois modos de exibição.
    fn status_bar(&mut self, ui: &mut Ui, r: Rect) {
        let c = ui.theme().colors.clone();
        ui.fill(r, STATUS_BG);
        let mut parts = vec![items_label(self.entries.len())];
        if !self.selection.is_empty() {
            let chosen = self.selected_entries();
            let bytes: u64 = chosen.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
            let mut selected = items_label(chosen.len()).replace("item", "item selected");
            if bytes > 0 {
                selected.push_str(&format!("  {}", human_size(bytes)));
            }
            parts.push(selected);
        }
        if let Some(job) = &self.job {
            parts = vec![job.label.clone()];
        } else if let Some(message) = &self.message {
            parts = vec![message.clone()];
        }
        // Cada parte seguida de uma barrinha, como no Windows.
        let mut x = r.x + 12.0;
        for part in parts {
            ui.draw_text_in(&part, r, x, SMALL, c.window_text);
            x += ui.measure(&part, SMALL).0 + 10.0;
            ui.fill(Rect::new(x, r.y + 6.0, 1.0, r.h - 12.0), c.window_text);
            x += 11.0;
        }
        self.view_buttons(ui, r);
    }

    /// Os dois botões de modo (detalhes e ícones grandes), na ponta direita.
    fn view_buttons(&mut self, ui: &mut Ui, r: Rect) {
        let c = ui.theme().colors.clone();
        let views = [
            (
                ViewMode::Details,
                &["view-list-details", "view-list-text"][..],
                "\u{2261}",
            ),
            (ViewMode::Icons, &["view-grid", "view-list-icons"][..], "\u{25A6}"),
        ];
        let mut x = r.x + r.w - 2.0 * 24.0 - 8.0;
        for (mode, icons, text) in views {
            let button = Rect::new(x, r.y + 1.0, 22.0, 22.0);
            let resp = ui.interact(ui.stable_id(&format!("view {text}")), button);
            if self.view == mode {
                ui.stroke(button, 1.0, c.accent);
            } else if resp.hovered {
                ui.fill(button, HOVER);
            }
            let px = (16.0 * ui.scale() as f32).round() as u32;
            match self.icons.get(icons, px) {
                Some(pixmap) => ui.draw_image(pixmap, x + 3.0, r.y + 4.0),
                None => ui.draw_text_in(text, button, x + 6.0, TEXT, c.window_text),
            }
            if resp.clicked {
                self.view = mode;
            }
            x += 24.0;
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
            ui.fill(r, LINE);
            ui.stroke(r, 1.0, HEADER_LINE);
            ui.draw_text_in(&label, r, r.x + 8.0, SMALL, c.window_text);
        }
    }
}

/// Onde começa cada coluna (nome, data, tipo, tamanho) numa linha.
fn columns(r: Rect) -> [f32; 4] {
    [r.x + 30.0, r.x + r.w * 0.46, r.x + r.w * 0.66, r.x + r.w * 0.86]
}

// ---------------------------------------------------------------------
// Desenhos pequenos (sem ícone do tema): setinhas, lupa e alfinete, feitos de
// quadradinhos de 1 ponto, como os ícones de traço fino do Windows.
// ---------------------------------------------------------------------

/// Uma setinha para baixo (⌄) de 9×5 com a ponta de cima em `(x, y)`.
pub(crate) fn draw_chevron_down(ui: &mut Ui, x: f32, y: f32, color: Color) {
    for i in 0..5 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + i, 1.0, 1.0), color);
        ui.fill(Rect::new(x + 8.0 - i, y + i, 1.0, 1.0), color);
    }
}

/// Uma setinha para a direita (›) de 5×9 com a ponta de cima em `(x, y)`.
pub(crate) fn draw_chevron_right(ui: &mut Ui, x: f32, y: f32, color: Color) {
    for i in 0..5 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + i, 1.0, 1.0), color);
        ui.fill(Rect::new(x + i, y + 8.0 - i, 1.0, 1.0), color);
    }
}

/// Uma lupa de 13×13 com o canto de cima em `(x, y)`.
pub(crate) fn draw_magnifier(ui: &mut Ui, x: f32, y: f32, color: Color) {
    ui.circle(x + 7.5, y + 5.5, 4.5, 1.0, color);
    for i in 0..4 {
        let i = i as f32;
        ui.fill(Rect::new(x + 3.0 - i, y + 9.0 + i, 1.0, 1.0), color);
    }
}

/// Um alfinete (o das pastas fixadas) de 10×12 com o canto de cima em `(x, y)`.
pub(crate) fn draw_pin(ui: &mut Ui, x: f32, y: f32, color: Color) {
    ui.fill(Rect::new(x + 2.0, y, 6.0, 1.0), color);
    ui.fill(Rect::new(x + 3.0, y + 1.0, 4.0, 4.0), color);
    ui.fill(Rect::new(x, y + 5.0, 10.0, 1.0), color);
    ui.fill(Rect::new(x + 4.5, y + 6.0, 1.0, 5.0), color);
}
