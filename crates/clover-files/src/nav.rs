//! O painel de navegação (à esquerda), como no Explorador do Windows 10:
//!
//! ```text
//!   ★ Quick access
//!       🖥 Desktop       📌      as pastas fixadas (o alfinete tira do Quick access)
//!       ⬇ Downloads      📌
//!   🖥 This PC
//!       🏠 Home                  a pasta pessoal, as do usuário e os discos
//!       💽 Local Disk (/)
//!   🗑 Trash
//! ```
//!
//! O painel rola (barra à direita) quando não cabe. Itens arrastados podem ser soltos
//! numa linha (na lixeira, apagam).

use std::path::{Path, PathBuf};

use clover_draw::file_icons::FileIcon;
use clover_ui::{Color, Rect, Ui};

use crate::listing::user_dirs;
use crate::view::{BG_NAV, TEXT, draw_pin};
use crate::{Files, kinds, places, trash};

const ROW_H: f32 = 24.0;
/// Quanto as linhas de dentro de um grupo andam para a direita.
const INDENT: f32 = 12.0;
const NAV_HOVER: Color = Color::hex(0x2B2B2B);
const NAV_SELECTED: Color = Color::hex(0x333333);
const NAV_SELECTED_HOVER: Color = Color::hex(0x404040);
const PIN_COLOR: Color = Color::hex(0x8A8A8A);

/// Uma linha do painel.
struct NavRow {
    label: String,
    path: PathBuf,
    /// Os ícones do tema (vazio: o da pasta).
    icons: Vec<&'static str>,
    indent: f32,
    /// Pasta fixada no Quick access (mostra o alfinete).
    pinned: bool,
}

impl Files {
    pub(crate) fn nav_pane(&mut self, ui: &mut Ui, r: Rect) {
        ui.fill(r, BG_NAV);
        ui.scroll_area("nav", 0.0, |ui| {
            for row in self.nav_rows() {
                if row.label.is_empty() {
                    ui.space(10.0);
                    continue;
                }
                self.nav_row(ui, &row);
            }
            ui.space(8.0);
        });
    }

    /// As linhas, de cima para baixo (uma linha sem nome = um espaço).
    fn nav_rows(&self) -> Vec<NavRow> {
        let row = |label: &str, path: PathBuf, icons: Vec<&'static str>, indent: f32| NavRow {
            label: label.to_string(),
            path,
            icons,
            indent,
            pinned: false,
        };
        let trash = trash::trash_dir().join("files");
        let mut rows = vec![row("", PathBuf::new(), vec![], 0.0)];
        rows.push(row(
            "Quick access",
            places::quick_access(),
            vec!["user-bookmarks", "bookmarks"],
            0.0,
        ));
        // As fixadas que não existem mais (apagadas, pendrive tirado) não aparecem.
        for path in self.pinned.iter().filter(|p| p.is_dir()) {
            let label = places::title_of(path, &self.home, &trash);
            let mut pinned = row(&label, path.clone(), vec![], INDENT);
            pinned.pinned = true;
            rows.push(pinned);
        }
        rows.push(row("", PathBuf::new(), vec![], 0.0));
        rows.push(row(
            "This PC",
            places::this_pc(),
            vec!["computer", "user-desktop"],
            0.0,
        ));
        rows.push(row("Home", self.home.clone(), vec![], INDENT));
        for (label, path) in user_dirs(&self.home) {
            rows.push(row(&label, path, vec![], INDENT));
        }
        for drive in &self.drives.list {
            let icons = kinds::drive_icons(drive.kind, &drive.path);
            rows.push(row(&drive.name, drive.path.clone(), icons, INDENT));
        }
        rows.push(row("", PathBuf::new(), vec![], 0.0));
        rows.push(row("Trash", trash, vec![], 0.0));
        rows
    }

    /// Uma linha: marcada quando é o lugar mostrado; clicar vai até ele.
    fn nav_row(&mut self, ui: &mut Ui, row: &NavRow) {
        let r = ui.allocate_tight(0.0, ROW_H);
        let id = ui.stable_id(&format!("nav {} {}", row.label, row.path.display()));
        let resp = ui.interact(id, r);
        let selected = self.current == row.path;
        let bg = match (selected, resp.hovered) {
            (true, true) => Some(NAV_SELECTED_HOVER),
            (true, false) => Some(NAV_SELECTED),
            (false, true) => Some(NAV_HOVER),
            _ => None,
        };
        if let Some(bg) = bg {
            ui.fill(r, bg);
        }
        let icons = if row.icons.is_empty() {
            self.place_icons(&row.path)
        } else {
            row.icons.clone()
        };
        let x = r.x + 12.0 + row.indent;
        self.draw_icon(ui, &icons, Some(FileIcon::Folder), x, r.y + 4.0, 16.0);
        let color = ui.theme().colors.window_text;
        let pin_w = if row.pinned { 22.0 } else { 0.0 };
        let text_box = Rect::new(r.x, r.y, r.w - pin_w - 4.0, r.h);
        ui.draw_text_in(&row.label, text_box, x + 24.0, TEXT, color);

        // O alfinete das fixadas: clicar nele tira do Quick access.
        let mut unpin = false;
        if row.pinned {
            let pin = Rect::new(r.x + r.w - 22.0, r.y, 20.0, r.h);
            let pin_resp = ui.interact(ui.stable_id(&format!("pin {}", row.path.display())), pin);
            let pin_color = if pin_resp.hovered { color } else { PIN_COLOR };
            draw_pin(ui, pin.x + 5.0, pin.y + 6.0, pin_color);
            unpin = pin_resp.clicked;
        }
        if unpin {
            self.unpin(&row.path);
        } else if resp.clicked {
            self.go(row.path.clone());
        }
        self.nav_drop_target(&row.path, resp.hovered);
    }

    /// Soltar itens arrastados numa linha do painel (os lugares de mentira não aceitam).
    fn nav_drop_target(&mut self, path: &Path, hovered: bool) {
        if !hovered || places::is_virtual(path) {
            return;
        }
        if let Some(drag) = self.drag.as_mut().filter(|d| d.moving) {
            drag.target = Some(path.to_path_buf());
        }
    }
}
