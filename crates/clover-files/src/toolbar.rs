//! A barra principal de botões e a barra de endereço (as duas primeiras barras do
//! Explorer++, embaixo dos menus).

use clover_draw::tool_icons::ToolIcon;
use clover_ui::{Key, Rect, Ui};

use crate::app::Explorer;
use crate::commands::Action;
use crate::item_icons::draw_place_icon;
use crate::places;
use crate::style::{
    ADDRESS_H, BAR_BG, DISABLED, HOVER, LINE, PRESSED, SELECTED, SMALL_ICON, TEXT_COLOR, TOOL_BUTTON,
    TOOLBAR_H,
};

/// Um botão da barra: o ícone, o comando que ele manda, e se está ativo e "ligado".
struct ToolButton {
    icon: ToolIcon,
    command: &'static str,
    enabled: bool,
    checked: bool,
}

/// Os botões, na ordem (`None` = um separador).
fn buttons(explorer: &Explorer) -> Vec<Option<ToolButton>> {
    let tab = explorer.tab();
    let has_selection = !tab.selection.is_empty() && !explorer.in_virtual();
    let can_paste = !explorer.in_virtual() && !explorer.in_trash();
    let button = |icon, command, enabled| {
        Some(ToolButton {
            icon,
            command,
            enabled,
            checked: false,
        })
    };
    vec![
        button(ToolIcon::Back, "go.back", !tab.back.is_empty()),
        button(ToolIcon::Forward, "go.forward", !tab.forward.is_empty()),
        button(ToolIcon::Up, "go.up", !explorer.in_virtual()),
        None,
        Some(ToolButton {
            icon: ToolIcon::Folders,
            command: "view.folders",
            enabled: true,
            checked: explorer.layout.folders,
        }),
        None,
        button(ToolIcon::Cut, "edit.cut", has_selection),
        button(ToolIcon::Copy, "edit.copy", has_selection),
        button(ToolIcon::Paste, "edit.paste", can_paste),
        button(ToolIcon::Delete, "file.delete", has_selection),
        button(
            ToolIcon::DeletePermanently,
            "file.delete_permanently",
            has_selection,
        ),
        button(
            ToolIcon::Properties,
            "file.properties",
            has_selection || !explorer.in_virtual(),
        ),
        None,
        button(ToolIcon::NewFolder, "actions.new_folder", can_paste),
        button(ToolIcon::CopyTo, "edit.copy_to", has_selection),
        button(
            ToolIcon::MoveTo,
            "edit.move_to",
            has_selection && !explorer.in_trash(),
        ),
        button(ToolIcon::Views, "view.next_mode", true),
        None,
        button(ToolIcon::Terminal, "file.open_terminal", true),
        button(ToolIcon::Refresh, "view.refresh", true),
        button(ToolIcon::NewTab, "file.new_tab", true),
        None,
        button(ToolIcon::AddBookmark, "bookmarks.add", true),
        button(ToolIcon::Bookmarks, "bookmarks.manage", true),
    ]
}

/// A barra principal de botões.
pub fn main_toolbar(explorer: &mut Explorer, ui: &mut Ui) {
    let bar = ui.allocate_tight(0.0, TOOLBAR_H);
    ui.fill(bar, BAR_BG);
    let mut x = bar.x + 4.0;
    let top = bar.y + (TOOLBAR_H - TOOL_BUTTON) / 2.0;
    for item in buttons(explorer) {
        let Some(button) = item else {
            ui.fill(Rect::new(x + 4.0, bar.y + 6.0, 1.0, TOOLBAR_H - 12.0), LINE);
            x += 9.0;
            continue;
        };
        let rect = Rect::new(x, top, TOOL_BUTTON, TOOL_BUTTON);
        x += TOOL_BUTTON;
        if tool_button(ui, rect, button.icon, button.enabled, button.checked) {
            explorer.actions.push(Action::Command(button.command.to_string()));
        }
    }
}

/// Um botão quadrado com ícone. Devolve se foi clicado (apagado não clica).
pub fn tool_button(ui: &mut Ui, rect: Rect, icon: ToolIcon, enabled: bool, checked: bool) -> bool {
    let id = ui.next_id("tool-button");
    let resp = ui.interact(id, rect);
    let background = if !enabled {
        None
    } else if resp.pressed {
        Some(PRESSED)
    } else if resp.hovered {
        Some(HOVER)
    } else if checked {
        Some(SELECTED)
    } else {
        None
    };
    if let Some(color) = background {
        ui.fill(rect, color);
    }
    let color = if enabled { TEXT_COLOR } else { DISABLED };
    let icon_x = rect.x + (rect.w - SMALL_ICON) / 2.0;
    let icon_y = rect.y + (rect.h - SMALL_ICON) / 2.0;
    ui.tool_icon(icon, icon_x, icon_y, SMALL_ICON, color);
    enabled && resp.clicked
}

/// A barra de endereço: o ícone do lugar, o caminho (dá para digitar outro) e o
/// botão "ir".
pub fn address_bar(explorer: &mut Explorer, ui: &mut Ui) {
    let bar = ui.allocate_tight(0.0, ADDRESS_H);
    ui.fill(bar, BAR_BG);
    let editing = ui.is_focused("address");
    if !editing {
        // Sem digitar, mostra sempre o lugar da aba aberta.
        explorer.address = places::address_text(explorer.location());
    }
    let location = explorer.location().to_path_buf();
    draw_place_icon(
        explorer,
        ui,
        &location,
        bar.x + 8.0,
        bar.y + (ADDRESS_H - SMALL_ICON) / 2.0,
        SMALL_ICON,
    );

    // O campo fica no lugar dele pelo cursor do layout (sem `region`, o nome
    // "address" vale para o `focus_text` do Ctrl+L).
    let field_x = bar.x + 32.0;
    let go_w = TOOL_BUTTON + 8.0;
    let field_w = (bar.w - 32.0 - go_w).max(80.0);
    ui.set_cursor(field_x, bar.y + 2.0);
    let current = places::address_text(explorer.location());
    ui.text_input_width("address", &mut explorer.address, &current, field_w);
    ui.set_cursor(bar.x, bar.y + bar.h);

    let go = Rect::new(
        field_x + field_w + 4.0,
        bar.y + (ADDRESS_H - TOOL_BUTTON) / 2.0,
        TOOL_BUTTON,
        TOOL_BUTTON,
    );
    let go_clicked = tool_button(ui, go, ToolIcon::Go, true, false);
    if (editing && ui.key_pressed(Key::Enter)) || go_clicked {
        let place = places::typed_place(&explorer.address, &explorer.home);
        explorer.actions.push(Action::GoTo(place));
        ui.clear_focus();
    } else if editing && ui.key_pressed(Key::Escape) {
        ui.clear_focus();
    }
}
