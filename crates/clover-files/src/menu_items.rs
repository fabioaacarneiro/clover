//! Os itens dos menus: a barra (File, Edit, Selection, View, Go, Actions, Bookmarks,
//! Tools, Help, como no Explorer++) e os menus de contexto da lista, da árvore, das abas e
//! das barras de favoritos e de programas. Cada item leva o nome
//! de um comando (`commands.rs`); as marcas de "ligado" vêm do estado atual.

use std::path::Path;

use clover_ui::MenuItem;

use crate::app::Explorer;
use crate::arrange::GroupBy;
use crate::columns::Column;
use crate::view_mode::ViewMode;

/// Os menus da barra, na ordem.
pub fn menu_bar(explorer: &Explorer) -> Vec<(&'static str, Vec<MenuItem>)> {
    vec![
        ("File", file_menu(explorer)),
        ("Edit", edit_menu(explorer)),
        ("Selection", selection_menu(explorer)),
        ("View", view_menu(explorer)),
        ("Go", go_menu(explorer)),
        ("Actions", actions_menu(explorer)),
        ("Bookmarks", bookmarks_menu(explorer)),
        ("Tools", tools_menu()),
        ("Help", vec![MenuItem::action("help.about", "About Clover Files")]),
    ]
}

fn file_menu(explorer: &Explorer) -> Vec<MenuItem> {
    let has_selection = !explorer.tab().selection.is_empty();
    let can_change = has_selection && !explorer.in_virtual();
    let mut items = vec![
        MenuItem::action("file.new_tab", "New Tab").shortcut("Ctrl+T"),
        MenuItem::action("file.close_tab", "Close Tab")
            .shortcut("Ctrl+W")
            .enabled(explorer.tabs.len() > 1),
        MenuItem::action("file.new_window", "New Window").shortcut("Ctrl+N"),
        MenuItem::separator(),
        MenuItem::action("file.open_terminal", "Open Terminal Here"),
        MenuItem::action("file.copy_folder_path", "Copy Folder Path"),
        MenuItem::action("file.copy_paths", "Copy File Paths").enabled(has_selection),
        MenuItem::separator(),
        MenuItem::action("file.delete", "Delete")
            .shortcut("Delete")
            .enabled(can_change),
        MenuItem::action("file.delete_permanently", "Delete Permanently")
            .shortcut("Shift+Delete")
            .enabled(can_change),
        MenuItem::action("file.rename", "Rename")
            .shortcut("F2")
            .enabled(can_change && !explorer.in_trash()),
        MenuItem::action("file.properties", "Properties")
            .shortcut("Alt+Enter")
            .enabled(!explorer.in_virtual() || has_selection),
    ];
    if explorer.in_trash() {
        items.push(MenuItem::separator());
        items.push(MenuItem::action("file.restore", "Restore").enabled(has_selection));
        items.push(MenuItem::action("file.empty_trash", "Empty Trash").enabled(explorer.trash_full));
    }
    let in_folder = !explorer.in_virtual() && !explorer.in_trash();
    items.push(MenuItem::separator());
    items.push(
        MenuItem::action("file.save_listing", "Save Folder Listing...").enabled(!explorer.in_virtual()),
    );
    items.push(
        MenuItem::action("file.permissions", "Set Permissions and Dates...")
            .enabled(in_folder && has_selection),
    );
    items.push(MenuItem::separator());
    items.push(MenuItem::action("file.exit", "Exit"));
    items
}

fn edit_menu(explorer: &Explorer) -> Vec<MenuItem> {
    let can_copy = !explorer.tab().selection.is_empty() && !explorer.in_virtual();
    let can_paste = !explorer.in_virtual() && !explorer.in_trash();
    let undo = match explorer.undo.last() {
        Some(step) => MenuItem::action("edit.undo", step.label()),
        None => MenuItem::action("edit.undo", "Undo").enabled(false),
    };
    vec![
        undo.shortcut("Ctrl+Z"),
        MenuItem::separator(),
        MenuItem::action("edit.cut", "Cut")
            .shortcut("Ctrl+X")
            .enabled(can_copy),
        MenuItem::action("edit.copy", "Copy")
            .shortcut("Ctrl+C")
            .enabled(can_copy),
        MenuItem::action("edit.paste", "Paste")
            .shortcut("Ctrl+V")
            .enabled(can_paste),
        MenuItem::action("edit.paste_shortcut", "Paste Shortcut").enabled(can_paste),
        MenuItem::action("edit.paste_hard_link", "Paste Hard Link").enabled(can_paste),
        MenuItem::separator(),
        MenuItem::action("edit.copy_to", "Copy To Folder...").enabled(can_copy),
        MenuItem::action("edit.move_to", "Move To Folder...").enabled(can_copy && !explorer.in_trash()),
    ]
}

fn selection_menu(explorer: &Explorer) -> Vec<MenuItem> {
    let has_selection = !explorer.tab().selection.is_empty();
    vec![
        MenuItem::action("selection.all", "Select All").shortcut("Ctrl+A"),
        MenuItem::action("selection.invert", "Invert Selection").shortcut("Ctrl+I"),
        MenuItem::action("selection.same_type", "Select All Of Same Type").enabled(has_selection),
        MenuItem::action("selection.none", "Select None").shortcut("Esc"),
        MenuItem::separator(),
        MenuItem::action("selection.wildcard", "Wildcard Select...").shortcut("Ctrl+Shift+A"),
        MenuItem::action("selection.wildcard_deselect", "Wildcard Deselect..."),
    ]
}

fn view_menu(explorer: &Explorer) -> Vec<MenuItem> {
    let layout = &explorer.layout;
    let toolbars = vec![
        MenuItem::action("view.toolbar", "Main Toolbar").checked(layout.toolbar),
        MenuItem::action("view.address_bar", "Address Bar").checked(layout.address_bar),
        MenuItem::action("view.bookmarks_bar", "Bookmarks Toolbar").checked(layout.bookmarks_bar),
        MenuItem::action("view.drives_bar", "Drives Toolbar").checked(layout.drives_bar),
        MenuItem::action("view.application_bar", "Application Toolbar").checked(layout.application_bar),
    ];
    vec![
        MenuItem::action("view.status_bar", "Status Bar").checked(layout.status_bar),
        MenuItem::action("view.folders", "Folders").checked(layout.folders),
        MenuItem::action("view.display_window", "Display Window").checked(layout.display_window),
        MenuItem::submenu("Toolbars", toolbars),
        MenuItem::separator(),
        MenuItem::submenu("View Mode", view_mode_items(explorer)),
        MenuItem::submenu("Sort By", sort_items(explorer)),
        MenuItem::submenu("Group By", group_items(explorer)),
        MenuItem::action("view.select_columns", "Select Columns..."),
        MenuItem::separator(),
        MenuItem::action("view.filter", "Filter...").checked(explorer.tab().filter.is_some()),
        MenuItem::action("view.clear_filter", "Clear Filter").enabled(explorer.tab().filter.is_some()),
        MenuItem::separator(),
        MenuItem::action("view.show_hidden", "Show Hidden Files")
            .shortcut("Ctrl+H")
            .checked(explorer.show_hidden),
        MenuItem::separator(),
        MenuItem::action("view.refresh", "Refresh").shortcut("F5"),
    ]
}

/// Os seis modos, com a marca no da aba aberta.
pub fn view_mode_items(explorer: &Explorer) -> Vec<MenuItem> {
    let mut items = Vec::new();
    for mode in ViewMode::ALL {
        let id = format!("view.mode.{}", mode.id());
        items.push(MenuItem::action(&id, mode.label()).checked(explorer.tab().view == mode));
    }
    items
}

/// Ordenar pelas colunas visíveis, e a direção.
fn sort_items(explorer: &Explorer) -> Vec<MenuItem> {
    let tab = explorer.tab();
    let mut items = Vec::new();
    for setting in &explorer.columns {
        if setting.visible {
            let id = format!("sort.{}", setting.column.id());
            items.push(MenuItem::action(&id, setting.column.title()).checked(tab.sort == setting.column));
        }
    }
    items.push(MenuItem::separator());
    items.push(MenuItem::action("sort.ascending", "Ascending").checked(tab.ascending));
    items.push(MenuItem::action("sort.descending", "Descending").checked(!tab.ascending));
    items
}

fn group_items(explorer: &Explorer) -> Vec<MenuItem> {
    let mut items = Vec::new();
    for group in GroupBy::ALL {
        let id = format!("group.{}", group.id());
        items.push(MenuItem::action(&id, group.label()).checked(explorer.tab().group_by == group));
    }
    items
}

/// Botão direito no título das colunas: mostrar/esconder cada uma.
pub fn header_menu(explorer: &Explorer) -> Vec<MenuItem> {
    let mut items = Vec::new();
    for setting in &explorer.columns {
        let id = format!("column.{}", setting.column.id());
        let item = MenuItem::action(&id, setting.column.title())
            .checked(setting.visible)
            .enabled(setting.column != Column::Name);
        items.push(item);
    }
    items.push(MenuItem::separator());
    items.push(MenuItem::action("view.select_columns", "Select Columns..."));
    items
}

fn go_menu(explorer: &Explorer) -> Vec<MenuItem> {
    let tab = explorer.tab();
    vec![
        MenuItem::action("go.back", "Back")
            .shortcut("Alt+Left")
            .enabled(!tab.back.is_empty()),
        MenuItem::action("go.forward", "Forward")
            .shortcut("Alt+Right")
            .enabled(!tab.forward.is_empty()),
        MenuItem::action("go.up", "Up")
            .shortcut("Alt+Up")
            .enabled(!explorer.in_virtual()),
        MenuItem::separator(),
        MenuItem::action("go.home", "Home").shortcut("Alt+Home"),
        MenuItem::action("go.this_pc", "This PC"),
        MenuItem::action("go.desktop", "Desktop"),
        MenuItem::action("go.documents", "Documents"),
        MenuItem::action("go.downloads", "Downloads"),
        MenuItem::action("go.music", "Music"),
        MenuItem::action("go.pictures", "Pictures"),
        MenuItem::action("go.videos", "Videos"),
        MenuItem::action("go.trash", "Trash"),
    ]
}

fn actions_menu(explorer: &Explorer) -> Vec<MenuItem> {
    let can_create = !explorer.in_virtual() && !explorer.in_trash();
    let entries = explorer.tab().selected_entries();
    let files = entries.iter().filter(|e| !e.is_dir).count();
    vec![
        MenuItem::action("actions.new_folder", "New Folder")
            .shortcut("Ctrl+Shift+N")
            .enabled(can_create),
        MenuItem::separator(),
        MenuItem::action("actions.split", "Split File...").enabled(can_create && files == 1),
        MenuItem::action("actions.merge", "Merge Files...").enabled(can_create && files >= 2),
        MenuItem::action("actions.destroy", "Destroy Files...").enabled(can_create && !entries.is_empty()),
    ]
}

/// O menu Tools: busca, cores por regra e opções.
fn tools_menu() -> Vec<MenuItem> {
    vec![
        MenuItem::action("tools.search", "Search...").shortcut("Ctrl+F"),
        MenuItem::separator(),
        MenuItem::action("tools.colors", "Customize Colors..."),
        MenuItem::action("tools.options", "Options..."),
    ]
}

/// Botão direito na lista: num item (abrir, copiar, apagar...) ou no espaço vazio
/// (colar, nova pasta, atualizar).
pub fn list_menu(explorer: &Explorer, on_item: bool) -> Vec<MenuItem> {
    let in_virtual = explorer.in_virtual();
    let in_trash = explorer.in_trash();
    if !on_item {
        return vec![
            MenuItem::submenu("View", view_mode_items(explorer)),
            MenuItem::submenu("Sort By", sort_items(explorer)),
            MenuItem::submenu("Group By", group_items(explorer)),
            MenuItem::action("view.refresh", "Refresh"),
            MenuItem::separator(),
            MenuItem::action("edit.paste", "Paste").enabled(!in_virtual && !in_trash),
            MenuItem::action("edit.paste_shortcut", "Paste Shortcut").enabled(!in_virtual && !in_trash),
            MenuItem::action("actions.new_folder", "New Folder").enabled(!in_virtual && !in_trash),
            MenuItem::separator(),
            MenuItem::action("file.open_terminal", "Open Terminal Here"),
            MenuItem::action("file.copy_folder_path", "Copy Folder Path"),
            MenuItem::action("file.properties", "Properties").enabled(!in_virtual),
        ];
    }
    if in_trash {
        return vec![
            MenuItem::action("file.restore", "Restore"),
            MenuItem::separator(),
            MenuItem::action("file.delete", "Delete Permanently"),
        ];
    }
    let has_folder = explorer.tab().selected_entries().iter().any(|e| e.is_dir);
    vec![
        MenuItem::action("file.open", "Open"),
        MenuItem::action("file.open_in_new_tab", "Open in New Tab").enabled(has_folder),
        MenuItem::separator(),
        MenuItem::action("edit.cut", "Cut").enabled(!in_virtual),
        MenuItem::action("edit.copy", "Copy").enabled(!in_virtual),
        MenuItem::separator(),
        MenuItem::action("edit.copy_to", "Copy To Folder...").enabled(!in_virtual),
        MenuItem::action("edit.move_to", "Move To Folder...").enabled(!in_virtual),
        MenuItem::separator(),
        MenuItem::action("file.delete", "Delete").enabled(!in_virtual),
        MenuItem::action("file.rename", "Rename").enabled(!in_virtual),
        MenuItem::separator(),
        MenuItem::action("file.copy_paths", "Copy Path"),
        MenuItem::action("file.properties", "Properties"),
    ]
}

/// Botão direito numa pasta da árvore.
pub fn tree_menu(path: &Path) -> Vec<MenuItem> {
    let id = format!("tree.new_tab:{}", path.display());
    vec![MenuItem::action(&id, "Open in New Tab")]
}

/// Botão direito numa aba (o número dela vai no fim de cada comando).
pub fn tab_menu(explorer: &Explorer, index: usize) -> Vec<MenuItem> {
    let tab = &explorer.tabs[index];
    let id = |name: &str| format!("tab.{name}.{index}");
    let has_parent = crate::places::parent(&tab.location).is_some();
    let can_close = explorer.tabs.len() > 1 && !tab.locked;
    vec![
        MenuItem::action("file.new_tab", "New Tab").shortcut("Ctrl+T"),
        MenuItem::action(&id("duplicate"), "Duplicate Tab"),
        MenuItem::action(&id("open_parent"), "Open Parent in New Tab").enabled(has_parent),
        MenuItem::separator(),
        MenuItem::action(&id("refresh"), "Refresh"),
        MenuItem::separator(),
        MenuItem::action(&id("rename"), "Rename Tab..."),
        MenuItem::action(&id("lock"), "Lock Tab").checked(tab.locked),
        MenuItem::action(&id("lock_address"), "Lock Tab and Address").checked(tab.address_locked),
        MenuItem::separator(),
        MenuItem::action(&id("close"), "Close Tab").enabled(can_close),
        MenuItem::action(&id("close_others"), "Close Other Tabs").enabled(explorer.tabs.len() > 1),
        MenuItem::action(&id("close_right"), "Close Tabs to the Right")
            .enabled(index + 1 < explorer.tabs.len()),
    ]
}

/// O menu Bookmarks: favoritar e organizar, e os favoritos (clique vai para a pasta).
fn bookmarks_menu(explorer: &Explorer) -> Vec<MenuItem> {
    let mut items = vec![
        MenuItem::action("bookmarks.add", "Bookmark This Tab...").shortcut("Ctrl+D"),
        MenuItem::action("bookmarks.add_all", "Bookmark All Tabs"),
        MenuItem::action("bookmarks.manage", "Manage Bookmarks...").shortcut("Ctrl+Shift+B"),
        MenuItem::separator(),
    ];
    if explorer.bookmarks.is_empty() {
        items.push(MenuItem::action("bookmarks.none", "(No bookmarks)").enabled(false));
    }
    for (index, bookmark) in explorer.bookmarks.iter().enumerate() {
        let id = format!("bookmark.go.{index}");
        items.push(MenuItem::action(&id, &bookmark.name));
    }
    items
}

/// Botão direito na barra de favoritos: num favorito (`index`) ou no espaço vazio.
pub fn bookmark_menu(index: Option<usize>) -> Vec<MenuItem> {
    let general = vec![
        MenuItem::action("bookmarks.add", "Bookmark This Tab..."),
        MenuItem::action("bookmarks.manage", "Manage Bookmarks..."),
    ];
    let Some(index) = index else {
        return general;
    };
    let id = |name: &str| format!("bookmark.{name}.{index}");
    let mut items = vec![
        MenuItem::action(&id("go"), "Open"),
        MenuItem::action(&id("new_tab"), "Open in New Tab"),
        MenuItem::separator(),
        MenuItem::action(&id("edit"), "Edit..."),
        MenuItem::action(&id("delete"), "Delete"),
        MenuItem::separator(),
    ];
    items.extend(general);
    items
}

/// Botão direito na barra de programas: num botão (`index`) ou no espaço vazio.
pub fn program_menu(explorer: &Explorer, index: Option<usize>) -> Vec<MenuItem> {
    let new = MenuItem::action("programs.new", "New Application Button...");
    let Some(index) = index else {
        return vec![new];
    };
    let id = |name: &str| format!("program.{name}.{index}");
    let last = explorer.programs.len().saturating_sub(1);
    vec![
        MenuItem::action(&id("run"), "Open"),
        MenuItem::separator(),
        MenuItem::action(&id("edit"), "Edit..."),
        MenuItem::action(&id("left"), "Move Left").enabled(index > 0),
        MenuItem::action(&id("right"), "Move Right").enabled(index < last),
        MenuItem::action(&id("delete"), "Delete"),
        MenuItem::separator(),
        new,
    ]
}
