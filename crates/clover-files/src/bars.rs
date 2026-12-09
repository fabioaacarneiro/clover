//! As barras de baixo do endereço (como no Explorer++), cada uma ligada pelo menu
//! View → Toolbars ou pelo `config.lua` (`files.bookmarks_bar`...):
//! - **favoritos**: um botão por favorito; clique vai para a pasta, botão do meio abre
//!   numa aba nova, botão direito abre o menu (abrir, editar, apagar);
//! - **discos**: um botão por disco (o mesmo que This PC mostra);
//! - **programas**: um botão por programa; clique roda o programa com os itens
//!   escolhidos (`programs.rs`).
//!
//! Botões que não cabem na largura da janela ficam de fora.

use clover_draw::file_icons::FileIcon;
use clover_ui::{MouseButton, Rect, Response, Ui};

use crate::app::Explorer;
use crate::commands::Action;
use crate::item_icons::{draw_named, draw_place_icon};
use crate::programs::icon_name;
use crate::style::{
    BAR_BG, DIM_TEXT, HOVER, LINE, PRESSED, SMALL_ICON, TEXT, TEXT_COLOR, TOOL_BUTTON, TOOLBAR_H,
};

/// Folgas de um botão: antes do ícone, entre o ícone e o nome, depois do nome.
const PAD_LEFT: f32 = 6.0;
const ICON_GAP: f32 = 6.0;
const PAD_RIGHT: f32 = 8.0;

/// Onde o próximo botão de uma barra entra, e onde a barra acaba.
struct Row {
    bar: Rect,
    x: f32,
}

impl Row {
    /// Uma barra nova embaixo da anterior, com a linha fina em cima.
    fn new(ui: &mut Ui) -> Row {
        let bar = ui.allocate_tight(0.0, TOOLBAR_H);
        ui.fill(bar, BAR_BG);
        ui.fill(Rect::new(bar.x, bar.y, bar.w, 1.0), LINE);
        Row { bar, x: bar.x + 4.0 }
    }

    /// O lugar de um botão com este nome (`None` se não cabe mais).
    fn next(&mut self, ui: &mut Ui, label: &str) -> Option<Rect> {
        let (text_w, _) = ui.measure(label, TEXT);
        let width = PAD_LEFT + SMALL_ICON + ICON_GAP + text_w + PAD_RIGHT;
        if self.x + width > self.bar.x + self.bar.w {
            return None;
        }
        let top = self.bar.y + (TOOLBAR_H - TOOL_BUTTON) / 2.0;
        let rect = Rect::new(self.x, top, width, TOOL_BUTTON);
        self.x += width + 2.0;
        Some(rect)
    }

    /// O resto da barra, depois do último botão (o botão direito ali abre o menu da
    /// barra).
    fn empty_part(&self) -> Rect {
        let right = self.bar.x + self.bar.w;
        Rect::new(self.x, self.bar.y, (right - self.x).max(0.0), self.bar.h)
    }
}

/// O fundo e o nome de um botão; o ícone fica por conta de quem chama.
fn bar_button(ui: &mut Ui, rect: Rect, label: &str) -> Response {
    let id = ui.next_id("bar-button");
    let resp = ui.interact(id, rect);
    if resp.pressed {
        ui.fill(rect, PRESSED);
    } else if resp.hovered {
        ui.fill(rect, HOVER);
    }
    let text_x = rect.x + PAD_LEFT + SMALL_ICON + ICON_GAP;
    ui.draw_text_in(label, rect, text_x, TEXT, TEXT_COLOR);
    resp
}

/// Onde o ícone de um botão começa.
fn icon_corner(rect: Rect) -> (f32, f32) {
    (rect.x + PAD_LEFT, rect.y + (rect.h - SMALL_ICON) / 2.0)
}

/// O botão do meio foi apertado em cima do botão.
fn middle_clicked(ui: &Ui, resp: &Response) -> bool {
    let middle = ui
        .input()
        .buttons
        .iter()
        .any(|b| b.button == MouseButton::Middle && b.pressed);
    middle && resp.hovered
}

/// O texto apagado de uma barra vazia (diz como pôr algo nela).
fn hint(ui: &mut Ui, row: &Row, text: &str) {
    ui.draw_text_in(text, row.bar, row.x + 6.0, TEXT, DIM_TEXT);
}

/// Onde o mouse está (para abrir um menu ali).
fn menu_at(ui: &Ui) -> Option<(f32, f32)> {
    ui.pointer_in_window()
}

pub fn bookmarks_bar(explorer: &mut Explorer, ui: &mut Ui) {
    let mut row = Row::new(ui);
    for index in 0..explorer.bookmarks.len() {
        let bookmark = explorer.bookmarks[index].clone();
        let Some(rect) = row.next(ui, &bookmark.name) else {
            break;
        };
        let resp = bar_button(ui, rect, &bookmark.name);
        let (x, y) = icon_corner(rect);
        draw_place_icon(explorer, ui, &bookmark.path, x, y, SMALL_ICON);
        if resp.clicked {
            explorer.actions.push(Action::GoTo(bookmark.path.clone()));
        } else if middle_clicked(ui, &resp) {
            let id = format!("tree.new_tab:{}", bookmark.path.display());
            explorer.actions.push(Action::Command(id));
        }
        if ui.right_clicked(rect)
            && let Some((x, y)) = menu_at(ui)
        {
            let index = Some(index);
            explorer.actions.push(Action::BookmarkMenu { index, x, y });
        }
    }
    if explorer.bookmarks.is_empty() {
        hint(ui, &row, "No bookmarks yet: press Ctrl+D to bookmark this folder");
    }
    if ui.right_clicked(row.empty_part())
        && let Some((x, y)) = menu_at(ui)
    {
        explorer.actions.push(Action::BookmarkMenu { index: None, x, y });
    }
}

pub fn drives_bar(explorer: &mut Explorer, ui: &mut Ui) {
    let mut row = Row::new(ui);
    for drive in explorer.drive_roots() {
        let Some(rect) = row.next(ui, &drive.label) else {
            break;
        };
        let resp = bar_button(ui, rect, &drive.label);
        let (x, y) = icon_corner(rect);
        draw_place_icon(explorer, ui, &drive.path, x, y, SMALL_ICON);
        if resp.clicked {
            explorer.actions.push(Action::GoTo(drive.path.clone()));
        } else if middle_clicked(ui, &resp) {
            let id = format!("tree.new_tab:{}", drive.path.display());
            explorer.actions.push(Action::Command(id));
        }
    }
}

pub fn application_bar(explorer: &mut Explorer, ui: &mut Ui) {
    let mut row = Row::new(ui);
    for index in 0..explorer.programs.len() {
        let program = explorer.programs[index].clone();
        let Some(rect) = row.next(ui, &program.name) else {
            break;
        };
        let resp = bar_button(ui, rect, &program.name);
        let (x, y) = icon_corner(rect);
        let icon = icon_name(&program.command);
        let names = [icon.as_str(), "application-x-executable"];
        draw_named(explorer, ui, &names, FileIcon::File, x, y, SMALL_ICON);
        if resp.clicked {
            explorer
                .actions
                .push(Action::Command(format!("program.run.{index}")));
        }
        if ui.right_clicked(rect)
            && let Some((x, y)) = menu_at(ui)
        {
            let index = Some(index);
            explorer.actions.push(Action::ProgramMenu { index, x, y });
        }
    }
    if explorer.programs.is_empty() {
        hint(ui, &row, "No programs yet: right-click here to add one");
    }
    if ui.right_clicked(row.empty_part())
        && let Some((x, y)) = menu_at(ui)
    {
        explorer.actions.push(Action::ProgramMenu { index: None, x, y });
    }
}
