//! Os menus dos ícones de sistema do painel, como no Windows 10:
//! - rede (clique direito): "Open Network & Internet settings";
//! - volume (clique direito): "Open Sound settings" e "Mute"/"Unmute";
//! - Bluetooth (clique esquerdo ou direito): adicionar e mostrar aparelhos, ligar ou
//!   desligar e abrir as Configurações;
//! - bateria (clique direito): "Open Power settings".
//!
//! As linhas de cada menu saem de funções puras (testadas no fim); o desenho é o
//! mesmo dos menus da bandeja (`clover_draw::menu`).

use clover_draw::menu::{MENU_W, MenuRow, menu_height, render_menu, row_at};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use crate::panel::Slot;
use crate::popups::Popup;
use crate::render::CloverElement;
use crate::state::Clover;

/// O que uma linha do menu faz.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SystemMenuAction {
    /// Abre `clover-settings <página>`.
    OpenSettings(&'static str),
    ToggleMute,
    /// Liga (`true`) ou desliga o Bluetooth.
    SetBluetooth(bool),
}

/// Uma linha do menu: texto e ação, ou um separador (`action = None`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuLine {
    pub label: &'static str,
    pub action: Option<SystemMenuAction>,
}

fn line(label: &'static str, action: SystemMenuAction) -> MenuLine {
    MenuLine {
        label,
        action: Some(action),
    }
}

fn separator() -> MenuLine {
    MenuLine {
        label: "",
        action: None,
    }
}

pub fn network_menu() -> Vec<MenuLine> {
    vec![line(
        "Open Network & Internet settings",
        SystemMenuAction::OpenSettings("network"),
    )]
}

pub fn volume_menu(muted: bool) -> Vec<MenuLine> {
    let mute = if muted { "Unmute" } else { "Mute" };
    vec![
        line("Open Sound settings", SystemMenuAction::OpenSettings("sound")),
        line(mute, SystemMenuAction::ToggleMute),
    ]
}

pub fn bluetooth_menu(powered: bool) -> Vec<MenuLine> {
    let turn = if powered {
        "Turn Bluetooth off"
    } else {
        "Turn Bluetooth on"
    };
    vec![
        line(
            "Add a Bluetooth Device",
            SystemMenuAction::OpenSettings("bluetooth"),
        ),
        line(
            "Show Bluetooth Devices",
            SystemMenuAction::OpenSettings("bluetooth"),
        ),
        separator(),
        line(turn, SystemMenuAction::SetBluetooth(!powered)),
        line("Open Settings", SystemMenuAction::OpenSettings("bluetooth")),
    ]
}

/// Ainda não há página de energia nas Configurações: abre a de monitores.
pub fn battery_menu() -> Vec<MenuLine> {
    vec![line(
        "Open Power settings",
        SystemMenuAction::OpenSettings("display"),
    )]
}

/// O menu aberto.
pub struct SystemMenu {
    /// O ícone do painel que abriu o menu.
    pub opener: Slot,
    lines: Vec<MenuLine>,
    pub area: Rectangle<i32, Logical>,
    hover: Option<usize>,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

impl SystemMenu {
    fn separators(&self) -> Vec<bool> {
        self.lines.iter().map(|l| l.action.is_none()).collect()
    }

    /// A linha em `y` (relativo ao alto do menu).
    fn row_at(&self, y: f64) -> Option<usize> {
        row_at(&self.separators(), y as i32)
    }
}

impl Clover {
    /// Abre o menu do ícone de sistema `slot` (se ele tem um), no ponto do clique.
    pub fn open_system_menu(&mut self, slot: Slot) {
        let lines = match slot {
            Slot::Network => network_menu(),
            Slot::Volume => volume_menu(self.system.volume.is_some_and(|(_, muted)| muted)),
            Slot::Bluetooth => bluetooth_menu(self.system.bluetooth == Some(true)),
            Slot::Battery => battery_menu(),
            _ => return,
        };
        self.close_popups();
        let separators: Vec<bool> = lines.iter().map(|l| l.action.is_none()).collect();
        let area = self.panel_menu_area(self.pointer_location, MENU_W, menu_height(&separators));
        self.popup = Some(Popup::SystemMenu(SystemMenu {
            opener: slot,
            lines,
            area,
            hover: None,
            drawn: None,
        }));
        self.dirty = true;
    }

    fn system_menu_mut(&mut self) -> Option<&mut SystemMenu> {
        match self.popup.as_mut() {
            Some(Popup::SystemMenu(menu)) => Some(menu),
            _ => None,
        }
    }

    pub fn system_menu_motion(&mut self, p: Point<f64, Logical>) {
        let Some(menu) = self.system_menu_mut() else {
            return;
        };
        let inside = menu.area.to_f64().contains(p);
        let hover = inside
            .then(|| menu.row_at(p.y - menu.area.loc.y as f64))
            .flatten();
        if hover != menu.hover {
            menu.hover = hover;
            self.dirty = true;
        }
    }

    /// Clique dentro do menu: faz a ação da linha e fecha.
    pub fn system_menu_press(&mut self, p: Point<f64, Logical>) {
        let Some(menu) = self.system_menu_mut() else {
            return;
        };
        let row = menu.row_at(p.y - menu.area.loc.y as f64);
        let Some(action) = row.and_then(|r| menu.lines.get(r)).and_then(|l| l.action) else {
            return;
        };
        self.close_popups();
        self.run_system_menu_action(action);
    }

    fn run_system_menu_action(&mut self, action: SystemMenuAction) {
        match action {
            SystemMenuAction::OpenSettings(page) => self.spawn(&format!("clover-settings {page}")),
            SystemMenuAction::ToggleMute => self.toggle_mute(),
            SystemMenuAction::SetBluetooth(on) => {
                // Já mostra o novo estado; o `bluetoothctl` roda em segundo plano.
                self.system.bluetooth = Some(on);
                std::thread::spawn(move || clover_system::bluetooth::set_powered(on));
            }
        }
        self.dirty = true;
    }

    pub fn system_menu_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let Clover {
            popup,
            text,
            config,
            theme_generation,
            ..
        } = self;
        let Some(Popup::SystemMenu(menu)) = popup.as_mut() else {
            return;
        };
        let key = format!("{scale}|{:?}|{theme_generation}", menu.hover);
        let fresh = matches!(&menu.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let rows: Vec<MenuRow> = menu
                .lines
                .iter()
                .map(|l| MenuRow {
                    label: l.label,
                    enabled: true,
                    separator: l.action.is_none(),
                    checked: None,
                    submenu: false,
                })
                .collect();
            let list = render_menu(text, &config.theme, &rows, menu.hover, scale);
            menu.drawn = Some((key, list));
        }
        let Some((_, list)) = &menu.drawn else {
            return;
        };
        let (loc, list) = (menu.area.loc, list.clone());
        self.piece_elements(renderer, "system menu", &list, loc, scale, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(lines: &[MenuLine]) -> Vec<&str> {
        lines.iter().map(|l| l.label).collect()
    }

    #[test]
    fn volume_muda_com_o_mudo() {
        assert_eq!(labels(&volume_menu(false)), ["Open Sound settings", "Mute"]);
        assert_eq!(labels(&volume_menu(true))[1], "Unmute");
    }

    #[test]
    fn bluetooth_muda_com_o_estado() {
        let on = bluetooth_menu(true);
        assert_eq!(
            labels(&on),
            [
                "Add a Bluetooth Device",
                "Show Bluetooth Devices",
                "",
                "Turn Bluetooth off",
                "Open Settings"
            ]
        );
        assert_eq!(on[2].action, None);
        assert_eq!(on[3].action, Some(SystemMenuAction::SetBluetooth(false)));
        let off = bluetooth_menu(false);
        assert_eq!(off[3].label, "Turn Bluetooth on");
        assert_eq!(off[3].action, Some(SystemMenuAction::SetBluetooth(true)));
    }

    #[test]
    fn rede_e_bateria_abrem_as_configuracoes() {
        assert_eq!(
            network_menu()[0].action,
            Some(SystemMenuAction::OpenSettings("network"))
        );
        assert_eq!(battery_menu()[0].label, "Open Power settings");
    }
}
