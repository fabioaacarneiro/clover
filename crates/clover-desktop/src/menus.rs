//! As linhas dos menus do botão direito (só a lista; testado). Cada item escolhido
//! volta para o app como o seu `id` (ex.: `"view.large"`), e o `app.rs` decide o que
//! fazer.

use clover_ui::MenuItem;

use crate::grid::IconSize;

/// O que o menu da área de trabalho precisa saber para pôr as marcas e apagar itens.
#[derive(Clone, Debug)]
pub struct DesktopMenuState {
    pub icon_size: IconSize,
    pub auto_arrange: bool,
    pub align_to_grid: bool,
    pub show_icons: bool,
    /// O nome da última ação que dá para desfazer (`None` = nada a desfazer).
    pub undo_label: Option<String>,
    pub can_paste: bool,
    /// As opções fixadas no `config.lua` (aparecem apagadas: D15).
    pub fixed: Fixed,
}

/// Quais opções o usuário fixou no `config.lua`.
#[derive(Clone, Debug, Default)]
pub struct Fixed {
    pub icon_size: bool,
    pub auto_arrange: bool,
    pub align_to_grid: bool,
    pub show_icons: bool,
    pub sort_by: bool,
}

/// O menu do botão direito no vazio.
pub fn desktop_menu(state: &DesktopMenuState) -> Vec<MenuItem> {
    let undo = match &state.undo_label {
        Some(label) => MenuItem::action("edit.undo", label).shortcut("Ctrl+Z"),
        None => MenuItem::action("edit.undo", "Undo")
            .shortcut("Ctrl+Z")
            .enabled(false),
    };
    vec![
        MenuItem::submenu("View", view_menu(state)),
        MenuItem::submenu("Sort by", sort_menu(&state.fixed)),
        MenuItem::action("desktop.refresh", "Refresh"),
        MenuItem::separator(),
        MenuItem::action("edit.paste", "Paste").enabled(state.can_paste),
        undo,
        MenuItem::separator(),
        MenuItem::submenu(
            "New",
            vec![
                MenuItem::action("new.folder", "Folder"),
                MenuItem::action("new.text", "Text Document"),
            ],
        ),
        MenuItem::separator(),
        MenuItem::action("open.display", "Display settings"),
        MenuItem::action("open.personalize", "Personalize"),
    ]
}

/// View: tamanho (com o ponto), arrumar, alinhar e mostrar os ícones.
fn view_menu(state: &DesktopMenuState) -> Vec<MenuItem> {
    let fixed = &state.fixed;
    let size = |id: &str, label: &str, value: IconSize| {
        MenuItem::action(id, label)
            .dot(state.icon_size == value)
            .enabled(!fixed.icon_size)
    };
    vec![
        size("view.large", "Large icons", IconSize::Large),
        size("view.medium", "Medium icons", IconSize::Medium),
        size("view.small", "Small icons", IconSize::Small),
        MenuItem::separator(),
        MenuItem::action("view.auto_arrange", "Auto arrange icons")
            .checked(state.auto_arrange)
            .enabled(!fixed.auto_arrange),
        MenuItem::action("view.align_to_grid", "Align icons to grid")
            .checked(state.align_to_grid)
            .enabled(!fixed.align_to_grid),
        MenuItem::separator(),
        MenuItem::action("view.show_icons", "Show desktop icons")
            .checked(state.show_icons)
            .enabled(!fixed.show_icons),
    ]
}

/// Sort by: nome, tamanho, tipo e data.
fn sort_menu(fixed: &Fixed) -> Vec<MenuItem> {
    let item = |id: &str, label: &str| MenuItem::action(id, label).enabled(!fixed.sort_by);
    vec![
        item("sort.name", "Name"),
        item("sort.size", "Size"),
        item("sort.type", "Item type"),
        item("sort.modified", "Date modified"),
    ]
}

/// O menu do botão direito num ícone (arquivo, pasta ou atalho de app).
pub fn item_menu() -> Vec<MenuItem> {
    vec![
        MenuItem::action("item.open", "Open"),
        MenuItem::action("item.open_with", "Open with..."),
        MenuItem::separator(),
        MenuItem::action("item.cut", "Cut").shortcut("Ctrl+X"),
        MenuItem::action("item.copy", "Copy").shortcut("Ctrl+C"),
        MenuItem::separator(),
        MenuItem::action("item.delete", "Delete").shortcut("Del"),
        MenuItem::action("item.rename", "Rename").shortcut("F2"),
        MenuItem::separator(),
        MenuItem::action("item.properties", "Properties"),
    ]
}

/// O menu do botão direito no Trash. `full`: tem algo para esvaziar.
pub fn trash_menu(full: bool) -> Vec<MenuItem> {
    vec![
        MenuItem::action("item.open", "Open"),
        MenuItem::separator(),
        MenuItem::action("trash.empty", "Empty Trash").enabled(full),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state() -> DesktopMenuState {
        DesktopMenuState {
            icon_size: IconSize::Medium,
            auto_arrange: false,
            align_to_grid: true,
            show_icons: true,
            undo_label: None,
            can_paste: true,
            fixed: Fixed::default(),
        }
    }

    /// O item com este id (procura também nos submenus).
    fn find(items: &[MenuItem], wanted: &str) -> Option<MenuItem> {
        for item in items {
            match item {
                MenuItem::Action { id, .. } if id == wanted => return Some(item.clone()),
                MenuItem::Submenu { items, .. } => {
                    if let Some(found) = find(items, wanted) {
                        return Some(found);
                    }
                }
                _ => {}
            }
        }
        None
    }

    fn marks(item: MenuItem) -> (bool, bool, bool) {
        match item {
            MenuItem::Action {
                enabled,
                checked,
                dot,
                ..
            } => (enabled, checked, dot),
            _ => panic!("não é uma ação"),
        }
    }

    #[test]
    fn marcas_do_view() {
        let menu = desktop_menu(&state());
        assert_eq!(marks(find(&menu, "view.medium").unwrap()), (true, false, true));
        assert_eq!(marks(find(&menu, "view.large").unwrap()), (true, false, false));
        assert_eq!(
            marks(find(&menu, "view.align_to_grid").unwrap()),
            (true, true, false)
        );
        assert_eq!(
            marks(find(&menu, "view.auto_arrange").unwrap()),
            (true, false, false)
        );
        assert_eq!(
            marks(find(&menu, "view.show_icons").unwrap()),
            (true, true, false)
        );
    }

    #[test]
    fn fixados_no_config_ficam_apagados() {
        let mut s = state();
        s.fixed.icon_size = true;
        s.fixed.sort_by = true;
        let menu = desktop_menu(&s);
        assert!(!marks(find(&menu, "view.small").unwrap()).0);
        assert!(!marks(find(&menu, "sort.name").unwrap()).0);
        assert!(marks(find(&menu, "view.show_icons").unwrap()).0);
    }

    #[test]
    fn desfazer_e_colar_apagados_sem_o_que_fazer() {
        let mut s = state();
        s.can_paste = false;
        let menu = desktop_menu(&s);
        assert!(!marks(find(&menu, "edit.undo").unwrap()).0);
        assert!(!marks(find(&menu, "edit.paste").unwrap()).0);
        s.undo_label = Some("Undo Rename".into());
        let menu = desktop_menu(&s);
        assert!(marks(find(&menu, "edit.undo").unwrap()).0);
    }

    #[test]
    fn menu_do_vazio_na_ordem_do_windows() {
        let labels: Vec<String> = desktop_menu(&state())
            .iter()
            .map(|item| match item {
                MenuItem::Action { label, .. } | MenuItem::Submenu { label, .. } => label.clone(),
                MenuItem::Separator => "-".into(),
            })
            .collect();
        assert_eq!(
            labels,
            [
                "View",
                "Sort by",
                "Refresh",
                "-",
                "Paste",
                "Undo",
                "-",
                "New",
                "-",
                "Display settings",
                "Personalize"
            ]
        );
    }

    #[test]
    fn menu_do_trash() {
        let menu = trash_menu(false);
        assert!(find(&menu, "item.open").is_some());
        assert!(!marks(find(&menu, "trash.empty").unwrap()).0);
        assert!(marks(find(&trash_menu(true), "trash.empty").unwrap()).0);
        assert!(find(&item_menu(), "item.properties").is_some());
    }
}
