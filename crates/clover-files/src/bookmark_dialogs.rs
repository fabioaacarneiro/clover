//! As caixas dos favoritos:
//! - "Add Bookmark" / "Edit Bookmark": o nome e a pasta de um favorito;
//! - "Manage Bookmarks" (organizar): a lista, com o nome e a pasta do escolhido para
//!   mudar ali mesmo, e os botões Move Up, Move Down e Delete. Duplo clique numa
//!   linha vai para a pasta.

use clover_ui::{Key, Rect, Ui};

use crate::app::Explorer;
use crate::bookmarks::{Bookmark, neighbor};
use crate::commands::Action;
use crate::item_icons::draw_place_icon;
use crate::places;
use crate::style::{DIM_TEXT, HOVER, SELECTED, SMALL_ICON, TEXT, TEXT_COLOR};

/// A caixa de um favorito: novo (`index` vazio) ou um que já existe.
pub struct BookmarkEdit {
    pub index: Option<usize>,
    pub name: String,
    pub location: String,
    /// O campo do nome já recebeu o foco.
    pub focused: bool,
}

/// A caixa de organizar: a linha escolhida e o que está nos campos dela.
pub struct ManageBookmarks {
    pub chosen: usize,
    pub name: String,
    pub location: String,
}

impl ManageBookmarks {
    /// A caixa com a linha `chosen` escolhida (os campos mostram o favorito dela).
    pub fn new(explorer: &Explorer, chosen: usize) -> ManageBookmarks {
        let mut manage = ManageBookmarks {
            chosen,
            name: String::new(),
            location: String::new(),
        };
        manage.fill_fields(&explorer.bookmarks);
        manage
    }

    fn fill_fields(&mut self, bookmarks: &[Bookmark]) {
        if let Some(bookmark) = bookmarks.get(self.chosen) {
            self.name = bookmark.name.clone();
            self.location = places::address_text(&bookmark.path);
        }
    }
}

const LINE_H: f32 = 26.0;
const LIST_H: f32 = 6.0 * LINE_H;

pub fn edit_dialog(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut edit) = explorer.bookmark_edit.take() else {
        return;
    };
    let title = if edit.index.is_some() {
        "Edit Bookmark"
    } else {
        "Add Bookmark"
    };
    let mut accepted = false;
    let mut cancelled = false;
    let close = ui.dialog(title, 460.0, 220.0, |ui| {
        ui.label("Name:");
        // O foco vai para o nome só ao abrir (senão o outro campo nunca o teria).
        if !edit.focused {
            ui.focus_text("bookmark-name");
            edit.focused = true;
        }
        ui.text_input("bookmark-name", &mut edit.name, "");
        ui.label("Location:");
        ui.text_input("bookmark-location", &mut edit.location, "");
        ui.row(|ui| {
            if ui.accent_button("OK").clicked || ui.key_pressed(Key::Enter) {
                accepted = true;
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if accepted {
        explorer.save_bookmark(edit.index, &edit.name, &edit.location);
    }
    if accepted || cancelled || close {
        ui.clear_focus();
    } else {
        explorer.bookmark_edit = Some(edit);
    }
}

pub fn manage_dialog(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut manage) = explorer.manage_bookmarks.take() else {
        return;
    };
    let mut done = false;
    let close = ui.dialog("Manage Bookmarks", 520.0, 420.0, |ui| {
        if explorer.bookmarks.is_empty() {
            ui.label_dim("No bookmarks. Use Bookmarks > Bookmark This Tab (Ctrl+D).");
        }
        ui.scroll_area("bookmark-list", LIST_H, |ui| {
            for index in 0..explorer.bookmarks.len() {
                if bookmark_line(explorer, ui, index, index == manage.chosen) {
                    manage.chosen = index;
                    manage.fill_fields(&explorer.bookmarks);
                }
            }
        });
        ui.space(8.0);
        fields(explorer, ui, &mut manage);
        ui.row(|ui| {
            let count = explorer.bookmarks.len();
            if ui.button("Move Up").clicked && count > 0 {
                let target = neighbor(manage.chosen, count, true);
                explorer.bookmarks.swap(manage.chosen, target);
                manage.chosen = target;
            }
            if ui.button("Move Down").clicked && count > 0 {
                let target = neighbor(manage.chosen, count, false);
                explorer.bookmarks.swap(manage.chosen, target);
                manage.chosen = target;
            }
            if ui.button("Delete").clicked && manage.chosen < count {
                explorer.bookmarks.remove(manage.chosen);
                manage.chosen = manage.chosen.min(count.saturating_sub(2));
                manage.fill_fields(&explorer.bookmarks);
            }
            if ui.accent_button("Close").clicked {
                done = true;
            }
        });
    });
    if close || done {
        ui.clear_focus();
    } else {
        explorer.manage_bookmarks = Some(manage);
    }
}

/// Os campos do favorito escolhido: o que for digitado já vale (é gravado com o
/// resto da lista).
fn fields(explorer: &mut Explorer, ui: &mut Ui, manage: &mut ManageBookmarks) {
    if manage.chosen >= explorer.bookmarks.len() {
        return;
    }
    ui.label("Name:");
    if ui.text_input("manage-name", &mut manage.name, "").changed {
        explorer.bookmarks[manage.chosen].name = manage.name.clone();
    }
    ui.label("Location:");
    if ui.text_input("manage-location", &mut manage.location, "").changed {
        let path = places::typed_place(&manage.location, &explorer.home);
        explorer.bookmarks[manage.chosen].path = path;
    }
}

/// Uma linha da lista: ícone, nome e a pasta (apagada). Devolve se foi escolhida.
fn bookmark_line(explorer: &mut Explorer, ui: &mut Ui, index: usize, chosen: bool) -> bool {
    let row = ui.allocate_tight(0.0, LINE_H);
    let id = ui.next_id("bookmark-line");
    let resp = ui.interact(id, row);
    if chosen {
        ui.fill(row, SELECTED);
    } else if resp.hovered {
        ui.fill(row, HOVER);
    }
    let bookmark = explorer.bookmarks[index].clone();
    let icon_y = row.y + (LINE_H - SMALL_ICON) / 2.0;
    draw_place_icon(explorer, ui, &bookmark.path, row.x + 6.0, icon_y, SMALL_ICON);
    let name_box = Rect::new(row.x, row.y, row.w * 0.4, row.h);
    ui.draw_text_in(&bookmark.name, name_box, row.x + 30.0, TEXT, TEXT_COLOR);
    let path_text = places::address_text(&bookmark.path);
    ui.draw_text_in(&path_text, row, row.x + row.w * 0.4 + 8.0, TEXT, DIM_TEXT);
    if resp.double_clicked {
        explorer.actions.push(Action::GoTo(bookmark.path));
    }
    resp.clicked
}
