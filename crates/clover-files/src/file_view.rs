//! A lista de arquivos da aba aberta: escolhe o desenho pelo modo de visão
//! (`details_view.rs` para Details, `grid_view.rs` para os outros) e guarda o que
//! todos os modos usam: o clique em um item, o campo de renomear, o espaço vazio,
//! as setas do teclado e o título dos grupos.
//!
//! Mouse: clique escolhe (Ctrl soma, Shift faz faixa), duplo clique abre, botão
//! direito abre o menu de contexto.

use clover_ui::{Key, Rect, Ui};

use crate::app::Explorer;
use crate::commands::Action;
use crate::listing::Entry;
use crate::style::{HEADER_LINE, HOVER, PANE_BG, SELECTED, SELECTED_HOVER, TEXT, TEXT_COLOR};
use crate::trash;
use crate::view_mode::{ViewMode, cells_per_line, move_index};

/// Altura do título de um grupo.
pub const GROUP_H: f32 = 30.0;
/// Largura da barra de rolagem (o espaço que ela tira da lista).
const SCROLLBAR_W: f32 = 12.0;

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let area = ui.area_rect();
    let top = ui.cursor().1;
    ui.fill(Rect::new(area.x, top, area.w, area.y + area.h - top), PANE_BG);
    let view = explorer.tab().view;
    keyboard(explorer, ui, view, area.w - SCROLLBAR_W, area.y + area.h - top);
    if let Some(message) = explorer.message.clone()
        && explorer.tab().entries.is_empty()
    {
        ui.space(12.0);
        ui.set_cursor(ui.cursor().0 + 16.0, ui.cursor().1);
        ui.label_dim(&message);
        return;
    }
    match view {
        ViewMode::Details => crate::details_view::draw(explorer, ui),
        ViewMode::List => crate::grid_view::draw_list(explorer, ui),
        _ => crate::grid_view::draw_grid(explorer, ui, view),
    }
}

/// O fundo (escolhido, mouse em cima) e os cliques de um item em `rect`. Devolve
/// se o mouse clicou nele (com qualquer botão).
pub fn item_interaction(
    explorer: &mut Explorer,
    ui: &mut Ui,
    index: usize,
    entry: &Entry,
    rect: Rect,
) -> bool {
    // Escolhido pelas setas: a área rola até ele aparecer (no quadro seguinte).
    if explorer.reveal_main && explorer.tab().main_index() == Some(index) {
        ui.reveal(rect);
        explorer.reveal_main = false;
    }
    let id = ui.next_id(&entry.name);
    let resp = ui.interact(id, rect);
    let selected = explorer.tab().selection.contains(&entry.name);
    let background = match (selected, resp.hovered) {
        (true, true) => Some(SELECTED_HOVER),
        (true, false) => Some(SELECTED),
        (false, true) => Some(HOVER),
        (false, false) => None,
    };
    if let Some(color) = background {
        ui.fill(rect, color);
    }
    let renaming_here = explorer.renaming.as_ref().is_some_and(|r| r.index == index);
    // Apertou aqui: pode virar um arrastar (dos escolhidos, se este é um deles).
    if resp.hovered && ui.input().pressed && !renaming_here {
        let paths = if selected {
            explorer.tab().selected_paths()
        } else {
            vec![entry.path.clone()]
        };
        if let Some(at) = ui.pointer_in_window() {
            explorer.press_on_items(paths, at);
        }
    }
    // Arrastando por cima de uma pasta: ela é o destino (contorno azul).
    if resp.hovered && entry.is_dir && explorer.dragging(ui) && explorer.can_drop_on(&entry.path) {
        explorer.drop_target = Some(entry.path.clone());
        let accent = ui.theme().colors.accent;
        ui.stroke(rect, 1.0, accent);
    }
    let (ctrl, shift) = (ui.input().ctrl, ui.input().shift);
    if resp.clicked && !renaming_here {
        let names = explorer.tab().names();
        explorer
            .tab_mut()
            .selection
            .click(&names, &entry.name, ctrl, shift);
    }
    if resp.double_clicked && !renaming_here {
        explorer.actions.push(Action::Open(index));
    }
    let right = ui.right_clicked(rect);
    if right {
        // O botão direito num item fora da escolha escolhe só ele (como no Windows).
        if !selected {
            explorer.tab_mut().selection.set(&entry.name);
        }
        if let Some((x, y)) = ui.pointer_in_window() {
            explorer.actions.push(Action::ListMenu { x, y, on_item: true });
        }
    }
    resp.clicked || right
}

/// O item `index` está sendo renomeado.
pub fn is_renaming(explorer: &Explorer, index: usize) -> bool {
    explorer.renaming.as_ref().is_some_and(|r| r.index == index)
}

/// O campo de renomear com o canto em `(x, y)` (o campo tem 32 de altura). Enter
/// (ou clique fora) troca o nome; Esc desiste.
pub fn rename_field(explorer: &mut Explorer, ui: &mut Ui, x: f32, y: f32, width: f32) {
    let Some(rename) = explorer.renaming.as_mut() else {
        return;
    };
    let (saved_x, saved_y) = ui.cursor();
    ui.set_cursor(x, y);
    if !rename.focused {
        ui.focus_text("rename");
        rename.focused = true;
    }
    ui.text_input_width("rename", &mut rename.name, "", width.max(60.0));
    ui.set_cursor(saved_x, saved_y);
    let focused = ui.is_focused("rename");
    if focused && ui.key_pressed(Key::Enter) {
        explorer
            .actions
            .push(Action::Command("file.finish_rename".into()));
        ui.clear_focus();
    } else if focused && ui.key_pressed(Key::Escape) {
        explorer
            .actions
            .push(Action::Command("file.cancel_rename".into()));
        ui.clear_focus();
    } else if !focused {
        // Clicou fora do campo: vale o nome digitado.
        explorer
            .actions
            .push(Action::Command("file.finish_rename".into()));
    }
}

/// O espaço vazio depois dos itens: clique tira a escolha, botão direito abre o
/// menu do fundo.
pub fn empty_space(explorer: &mut Explorer, ui: &mut Ui, rest: Rect, clicked_item: bool) {
    let id = ui.next_id("empty-space");
    let resp = ui.interact(id, rest);
    if resp.clicked && !clicked_item {
        explorer.tab_mut().selection.clear();
    }
    if ui.right_clicked(rest) && !clicked_item {
        explorer.tab_mut().selection.clear();
        if let Some((x, y)) = ui.pointer_in_window() {
            explorer.actions.push(Action::ListMenu { x, y, on_item: false });
        }
    }
}

/// O título de um grupo: o nome e uma linha fina até a borda.
pub fn group_header(ui: &mut Ui, title: &str) {
    let rect = ui.allocate_tight(0.0, GROUP_H);
    let (w, _) = ui.measure(title, TEXT);
    let text_rect = Rect::new(rect.x, rect.y + 6.0, rect.w, rect.h - 6.0);
    ui.draw_text_in(title, text_rect, rect.x + 8.0, TEXT, TEXT_COLOR);
    let line_x = rect.x + 8.0 + w + 10.0;
    let line_y = (text_rect.y + text_rect.h / 2.0).round();
    ui.fill(
        Rect::new(line_x, line_y, (rect.x + rect.w - line_x - 8.0).max(0.0), 1.0),
        HEADER_LINE,
    );
}

/// Na lixeira: a pasta de onde o item veio.
pub fn original_location(entry: &Entry) -> String {
    let trash_dir = trash::trash_dir();
    match trash::original_path(&trash_dir, &entry.name) {
        Some(path) => path.parent().map(|p| p.display().to_string()).unwrap_or_default(),
        None => String::new(),
    }
}

/// Setas, Home e End mudam o item escolhido (Shift estende a escolha). Nas grades,
/// cima/baixo pulam uma linha; na lista em colunas, esquerda/direita pulam uma
/// coluna.
fn keyboard(explorer: &mut Explorer, ui: &mut Ui, view: ViewMode, width: f32, height: f32) {
    if ui.typing() || explorer.menu.is_open() || explorer.tab().entries.is_empty() {
        return;
    }
    let count = explorer.tab().entries.len();
    let (cell_w, cell_h) = view.cell_size();
    let per_line = match view {
        ViewMode::Details => 1,
        ViewMode::List => ((height / cell_h).floor() as usize).max(1),
        _ => cells_per_line(width, cell_w),
    };
    let current = explorer.tab().main_index();
    let mut target = None;
    for key in ui.input().keys.clone() {
        let moves = matches!(
            key,
            Key::Up | Key::Down | Key::Left | Key::Right | Key::Home | Key::End
        );
        // Em detalhes, esquerda e direita não mudam a escolha (uma linha por item).
        let sideways = matches!(key, Key::Left | Key::Right);
        if !moves || (view == ViewMode::Details && sideways) {
            continue;
        }
        // Várias teclas no mesmo quadro (tecla segurada, digitação rápida): cada uma
        // anda a partir de onde a anterior parou.
        let from = target.or(current);
        target = Some(match from {
            Some(index) => move_index(index, key, per_line, view.flows_in_columns(), count),
            None => 0,
        });
    }
    let Some(index) = target else {
        return;
    };
    let shift = ui.input().shift;
    let names = explorer.tab().names();
    let name = names[index].clone();
    explorer.tab_mut().selection.click(&names, &name, false, shift);
    explorer.reveal_main = true;
    ui.request_repaint();
}
