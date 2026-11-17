//! O desenho do gerenciador de arquivos: acesso rápido, barras, a lista (detalhes ou
//! ícones grandes) e o arrastar. As ações chamadas daqui ficam no `main.rs`.

use std::path::PathBuf;

use olwm_draw::file_icons::FileIcon;
use olwm_ui::{Rect, Ui};

use crate::listing::{human_size, kind_label, user_dirs};
use crate::ops::items_label;
use crate::thumbs::is_picture;
use crate::{Confirm, Drag, Files, ViewMode, trash};

/// Altura de cada linha da lista em detalhes.
const ROW_H: f32 = 28.0;
/// Tamanho de cada item nos ícones grandes, e do ícone dentro dele.
const TILE_W: f32 = 104.0;
const TILE_H: f32 = 112.0;
const BIG_ICON: f32 = 64.0;
/// Quanto o mouse anda, com o botão apertado, até virar arrastar.
const DRAG_START: f32 = 6.0;

impl Files {
    // ---------------------------------------------------------------------
    // Barras
    // ---------------------------------------------------------------------

    pub(crate) fn quick_access(&mut self, ui: &mut Ui) {
        ui.padding(8.0);
        ui.label_dim("Quick access");
        let mut places = vec![("Home".to_string(), self.home.clone())];
        places.extend(user_dirs(&self.home));
        places.push(("Trash".to_string(), trash::trash_dir().join("files")));
        places.push(("File system".to_string(), PathBuf::from("/")));
        for (label, path) in places {
            let resp = ui.nav_item(&label, self.current == path);
            if resp.clicked {
                self.go(path.clone());
            }
            // Soltar itens arrastados num lugar do acesso rápido (a lixeira apaga).
            if resp.hovered
                && let Some(drag) = self.drag.as_mut().filter(|d| d.moving)
            {
                drag.target = Some(path);
            }
        }
    }

    pub(crate) fn toolbar(&mut self, ui: &mut Ui) {
        ui.row(|ui| {
            if ui.button("\u{2190}").clicked {
                self.go_back();
            }
            if ui.button("\u{2192}").clicked {
                self.go_forward();
            }
            if ui.button("\u{2191}").clicked {
                self.go_up();
            }
            ui.text_input("address", &mut self.address, "Address");
            if ui.button("Go").clicked {
                let dir = PathBuf::from(self.address.trim());
                self.go(dir);
            }
        });
        ui.row(|ui| {
            if self.in_trash() {
                self.trash_buttons(ui);
            } else {
                self.file_buttons(ui);
            }
            let other_view = match self.view {
                ViewMode::Details => "Large icons",
                ViewMode::Icons => "Details",
            };
            if ui.button(other_view).clicked {
                self.view = match self.view {
                    ViewMode::Details => ViewMode::Icons,
                    ViewMode::Icons => ViewMode::Details,
                };
            }
            let mut hidden = self.show_hidden;
            if ui.checkbox("Hidden items", &mut hidden).changed {
                self.show_hidden = hidden;
                self.reload();
            }
        });
    }

    fn file_buttons(&mut self, ui: &mut Ui) {
        if ui.button("New folder").clicked {
            self.new_folder();
        }
        if ui.button("Rename").clicked {
            self.start_rename();
        }
        if ui.button("Delete").clicked {
            self.delete_selected();
        }
        if ui.button("Cut").clicked {
            self.copy(ui, true);
        }
        if ui.button("Copy").clicked {
            self.copy(ui, false);
        }
        if ui.button("Paste").clicked {
            self.paste(ui);
        }
    }

    fn trash_buttons(&mut self, ui: &mut Ui) {
        if ui.button("Restore").clicked {
            self.restore_selected();
        }
        if ui.button("Delete permanently").clicked {
            self.delete_selected();
        }
        if ui.button("Empty trash").clicked && !self.entries.is_empty() {
            self.confirm = Some(Confirm::EmptyTrash);
        }
    }

    /// A linha de estado: a pergunta de apagar de vez, ou a mensagem, ou a contagem.
    pub(crate) fn status(&mut self, ui: &mut Ui) {
        if let Some(confirm) = self.confirm.clone() {
            let question = match &confirm {
                Confirm::EmptyTrash => format!("Empty the Trash ({})?", items_label(self.entries.len())),
                Confirm::DeleteForever(names) => format!("Permanently delete {}?", items_label(names.len())),
            };
            ui.row(|ui| {
                ui.label(&question);
                if ui.accent_button("Delete").clicked {
                    self.confirmed();
                }
                if ui.button("Cancel").clicked {
                    self.confirm = None;
                }
            });
            return;
        }
        let mut text = items_label(self.entries.len());
        if !self.selection.is_empty() {
            text.push_str(&format!(", {} selected", self.selection.len()));
        }
        if let Some(job) = &self.job {
            text = job.label.clone();
        } else if let Some(message) = &self.message {
            text = message.clone();
        }
        ui.label_dim(&text);
    }

    // ---------------------------------------------------------------------
    // Lista
    // ---------------------------------------------------------------------

    /// A lista da pasta, no modo escolhido.
    pub(crate) fn items(&mut self, ui: &mut Ui) {
        if self.view == ViewMode::Details {
            self.details_header(ui);
        }
        let mut open = None;
        ui.scroll_area("list", 0.0, |ui| {
            open = match self.view {
                ViewMode::Details => self.detail_rows(ui),
                ViewMode::Icons => self.icon_tiles(ui),
            };
        });
        if let Some(i) = open {
            self.open(i);
        }
    }

    fn details_header(&mut self, ui: &mut Ui) {
        let header = ui.allocate(0.0, 24.0);
        let dim = ui.theme().colors.text_dim;
        let cols = columns(header);
        let third = if self.in_trash() {
            "Original location"
        } else {
            "Type"
        };
        for (label, x) in [
            ("Name", cols[0]),
            ("Date modified", cols[1]),
            (third, cols[2]),
            ("Size", cols[3]),
        ] {
            ui.draw_text_in(label, header, x, 13.0, dim);
        }
    }

    /// As linhas em detalhes. Devolve o índice do item a abrir (duplo clique).
    fn detail_rows(&mut self, ui: &mut Ui) -> Option<usize> {
        let mut open = None;
        for i in 0..self.entries.len() {
            let r = ui.allocate(0.0, ROW_H);
            if let Some(index) = self.item_interaction(ui, i, r) {
                open = Some(index);
            }
            self.detail_row(ui, i, r);
        }
        open
    }

    fn detail_row(&mut self, ui: &mut Ui, i: usize, r: Rect) {
        let entry = self.entries[i].clone();
        let c = ui.theme().colors.clone();
        let cols = columns(r);
        ui.file_icon(icon_of(entry.is_dir), r.x + 8.0, r.y + (ROW_H - 16.0) / 2.0, 16.0);
        if self.renaming_index() == Some(i) {
            let width = cols[1] - r.x - 40.0;
            self.rename_field(ui, r.x + 30.0, r.y - 2.0, width);
        } else {
            let name_box = Rect::new(r.x, r.y, cols[1] - r.x - 8.0, r.h);
            ui.draw_text_in(&entry.name, name_box, cols[0], 14.0, c.window_text);
        }
        if let Some(time) = entry.modified {
            let date = chrono::DateTime::<chrono::Local>::from(time)
                .format("%d/%m/%Y %H:%M")
                .to_string();
            ui.draw_text_in(&date, r, cols[1], 14.0, c.text_dim);
        }
        let third = match self.origins.get(&entry.name) {
            Some(origin) => origin.parent().unwrap_or(origin).display().to_string(),
            None => kind_label(&entry),
        };
        let third_box = Rect::new(r.x, r.y, cols[3] - r.x - 8.0, r.h);
        ui.draw_text_in(&third, third_box, cols[2], 14.0, c.text_dim);
        if !entry.is_dir {
            ui.draw_text_in(&human_size(entry.size), r, cols[3], 14.0, c.text_dim);
        }
    }

    /// Os ícones grandes, em linhas que enchem a largura. Devolve o item a abrir.
    fn icon_tiles(&mut self, ui: &mut Ui) -> Option<usize> {
        let per_row = ((ui.available_width() / TILE_W) as usize).max(1);
        let mut open = None;
        let mut first = 0;
        while first < self.entries.len() {
            let line = ui.allocate(0.0, TILE_H);
            let last = (first + per_row).min(self.entries.len());
            for i in first..last {
                let x = line.x + (i - first) as f32 * TILE_W;
                let tile = Rect::new(x, line.y, TILE_W - 4.0, TILE_H - 4.0);
                if let Some(index) = self.item_interaction(ui, i, tile) {
                    open = Some(index);
                }
                self.icon_tile(ui, i, tile);
            }
            first = last;
        }
        open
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
            None => ui.file_icon(icon_of(entry.is_dir), r.x + (r.w - 48.0) / 2.0, r.y + 14.0, 48.0),
        }
        if self.renaming_index() == Some(i) {
            self.rename_field(ui, r.x, r.y + BIG_ICON + 6.0, r.w);
            return;
        }
        let color = ui.theme().colors.window_text;
        let (text_w, _) = ui.measure(&entry.name, 13.0);
        let max_w = r.w - 8.0;
        let x = r.x + 4.0 + ((max_w - text_w) / 2.0).max(0.0);
        ui.draw_text(&entry.name, x, r.y + BIG_ICON + 14.0, 13.0, color, Some(max_w));
    }

    /// Clique, Ctrl/Shift+clique, duplo clique, começo do arrastar e alvo de soltar de
    /// um item (linha ou ícone), com o fundo dele. Devolve o índice se for para abrir.
    fn item_interaction(&mut self, ui: &mut Ui, i: usize, r: Rect) -> Option<usize> {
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

        let c = ui.theme().colors.clone();
        if is_target {
            ui.fill(r, c.control);
            ui.stroke(r, 1.0, c.accent);
        } else if self.selection.contains(&entry.name) {
            ui.fill(r, c.control_pressed);
        } else if resp.hovered {
            ui.fill(r, c.control);
        }
        resp.double_clicked.then_some(i)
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
            let (w, _) = ui.measure(&label, 13.0);
            let r = Rect::new(x + 14.0, y + 14.0, w + 16.0, 24.0);
            let c = ui.theme().colors.clone();
            ui.fill(r, c.control);
            ui.stroke(r, 1.0, c.text_dim);
            ui.draw_text_in(&label, r, r.x + 8.0, 13.0, c.window_text);
        }
    }
}

/// Onde começa cada coluna (nome, data, tipo, tamanho) numa linha.
fn columns(r: Rect) -> [f32; 4] {
    [r.x + 32.0, r.x + r.w * 0.46, r.x + r.w * 0.68, r.x + r.w * 0.86]
}

fn icon_of(is_dir: bool) -> FileIcon {
    if is_dir { FileIcon::Folder } else { FileIcon::File }
}
