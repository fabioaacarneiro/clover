//! A Central de Ações do Windows 10 (o ícone de notificações à direita do painel):
//! as notificações agrupadas por app, "Clear all notifications" e os botões rápidos
//! (Network, Bluetooth, Airplane mode, Focus assist, Tiling, All settings).
//!
//! Abrir a Central marca tudo como visto: os avisos somem da tela e o ícone do painel
//! volta a ficar vazado.

use clover_config::settings::SettingValue;
use clover_config::{ModeArg, WmMode};
use clover_draw::indicators::Indicator;
use clover_draw::panel::action_center::{
    self as drawing, CARD_W, Hit, View, WIDTH, entries, layout, max_scroll,
};
use clover_draw::panel::network::Tile;
use clover_draw::panel::toast::{Card, CardHit, card_layout};
use clover_notify::CloseReason;
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use crate::popups::Popup;
use crate::render::CloverElement;
use crate::state::Clover;

pub struct ActionCenter {
    pub area: Rectangle<i32, Logical>,
    /// Quanto a lista rolou (pontos).
    scroll: i32,
    hover: Option<Hit>,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

/// Os botões rápidos, na ordem do Windows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAction {
    Network,
    Bluetooth,
    Airplane,
    FocusAssist,
    Tiling,
    AllSettings,
}

const QUICK_ACTIONS: [QuickAction; 6] = [
    QuickAction::Network,
    QuickAction::Bluetooth,
    QuickAction::Airplane,
    QuickAction::FocusAssist,
    QuickAction::Tiling,
    QuickAction::AllSettings,
];

/// O caminho da opção do Focus assist no `settings.lua` e no `config.lua`.
const FOCUS_ASSIST: &str = "notifications.focus_assist";

impl QuickAction {
    fn label(self) -> &'static str {
        match self {
            QuickAction::Network => "Network",
            QuickAction::Bluetooth => "Bluetooth",
            QuickAction::Airplane => "Airplane mode",
            QuickAction::FocusAssist => "Focus assist",
            QuickAction::Tiling => "Tiling",
            QuickAction::AllSettings => "All settings",
        }
    }

    fn icon(self) -> Indicator {
        match self {
            QuickAction::Network => Indicator::Wifi { bars: 4 },
            QuickAction::Bluetooth => Indicator::Bluetooth { on: true },
            QuickAction::Airplane => Indicator::Airplane,
            QuickAction::FocusAssist => Indicator::FocusAssist,
            QuickAction::Tiling => Indicator::Tiling,
            QuickAction::AllSettings => Indicator::Settings,
        }
    }
}

impl Clover {
    /// O botão rápido está ligado (fundo na cor de destaque)?
    fn quick_action_on(&self, action: QuickAction) -> bool {
        match action {
            QuickAction::Network => self.system.wifi_on && !self.system.airplane,
            QuickAction::Bluetooth => self.system.bluetooth == Some(true),
            QuickAction::Airplane => self.system.airplane,
            QuickAction::FocusAssist => self.config.notifications.focus_assist,
            QuickAction::Tiling => self.mode == WmMode::Tiling,
            QuickAction::AllSettings => false,
        }
    }

    /// O usuário fixou o Focus assist no `config.lua` (o botão não muda nada).
    fn focus_assist_fixed(&self) -> bool {
        let Some(path) = &self.config.path else {
            return false;
        };
        let fixed = clover_config::settings::fixed_by_config(path);
        clover_config::settings::is_fixed(&fixed, FOCUS_ASSIST)
    }

    fn run_quick_action(&mut self, action: QuickAction) {
        match action {
            QuickAction::Network => {
                let on = !self.system.wifi_on;
                self.system.wifi_on = on;
                std::thread::spawn(move || clover_system::network::set_wifi_enabled(on));
            }
            QuickAction::Bluetooth => {
                let on = self.system.bluetooth != Some(true);
                if self.system.bluetooth.is_some() {
                    self.system.bluetooth = Some(on);
                    std::thread::spawn(move || clover_system::bluetooth::set_powered(on));
                }
            }
            QuickAction::Airplane => self.network_toggle_airplane(),
            QuickAction::FocusAssist => self.toggle_focus_assist(),
            QuickAction::Tiling => self.run(clover_config::Action::LayoutMode(ModeArg::Toggle)),
            QuickAction::AllSettings => {
                self.close_popups();
                self.spawn("clover-settings");
            }
        }
        self.dirty = true;
    }

    /// Liga ou desliga o Focus assist e grava no `settings.lua` (como as Configurações).
    fn toggle_focus_assist(&mut self) {
        if self.focus_assist_fixed() {
            return;
        }
        let Some(path) = self.config.path.clone() else {
            return;
        };
        let on = !self.config.notifications.focus_assist;
        // Já muda aqui; a releitura do arquivo (1 s) confirma.
        self.config.notifications.focus_assist = on;
        if let Err(e) = clover_config::settings::save_one(&path, FOCUS_ASSIST, SettingValue::Bool(on)) {
            tracing::warn!("focus assist: {e}");
        }
    }

    pub fn open_action_center(&mut self) {
        self.close_popups();
        let work = self.work_area_at(self.pointer_location);
        let area = self.popup_area_at_right(WIDTH, work.size.h);
        self.popup = Some(Popup::ActionCenter(ActionCenter {
            area,
            scroll: 0,
            hover: None,
            drawn: None,
        }));
        // Tudo visto: os avisos saem da tela e o ícone fica vazado.
        self.notifications.unread = false;
        self.hide_toasts();
        self.dirty = true;
    }

    /// As notificações da mais nova para a mais velha (a ordem da lista).
    fn center_notifications(&self) -> Vec<clover_notify::Notification> {
        self.notifications
            .stored
            .iter()
            .rev()
            .map(|s| s.notification.clone())
            .collect()
    }

    /// As horas, na mesma ordem de `center_notifications`.
    fn center_times(&self) -> Vec<String> {
        self.notifications
            .stored
            .iter()
            .rev()
            .map(|s| s.time.clone())
            .collect()
    }

    /// A parte da Central em `p` (na tela).
    fn action_center_hit(&self, p: Point<f64, Logical>) -> Option<Hit> {
        let Some(Popup::ActionCenter(center)) = &self.popup else {
            return None;
        };
        let list = self.center_notifications();
        let apps: Vec<&str> = list.iter().map(|n| n.app_name.as_str()).collect();
        let cards: Vec<_> = list
            .iter()
            .map(|n| card_layout(CARD_W, false, !n.body.is_empty(), 0))
            .collect();
        let heights: Vec<i32> = cards.iter().map(|c| c.height).collect();
        let shape = layout(
            center.area.size.h,
            &entries(&apps),
            &heights,
            center.scroll,
            QUICK_ACTIONS.len(),
        );
        let x = (p.x - center.area.loc.x as f64) as i32;
        let y = (p.y - center.area.loc.y as f64) as i32;
        drawing::hit_at(&shape, &cards, x, y)
    }

    pub fn action_center_motion(&mut self, p: Point<f64, Logical>) {
        let hit = self.action_center_hit(p);
        if let Some(Popup::ActionCenter(center)) = self.popup.as_mut()
            && center.hover != hit
        {
            center.hover = hit;
            self.dirty = true;
        }
    }

    pub fn action_center_press(&mut self, p: Point<f64, Logical>, button: u32) {
        if button != crate::input::BTN_LEFT {
            return;
        }
        let list = self.center_notifications();
        match self.action_center_hit(p) {
            Some(Hit::Manage) => {
                // Ainda não há página "Notifications & actions": a página inicial.
                self.close_popups();
                self.spawn("clover-settings");
            }
            Some(Hit::Clear) => {
                for n in &list {
                    self.notification_closed(n.id, CloseReason::Dismissed);
                }
                self.notifications.stored.clear();
                self.dirty = true;
            }
            Some(Hit::Tile(i)) => self.run_quick_action(QUICK_ACTIONS[i]),
            Some(Hit::Card(i, part)) => {
                let Some(n) = list.get(i) else { return };
                let has_default = n.actions.iter().any(|(key, _)| key == "default");
                match part {
                    CardHit::Body if has_default => self.invoke_notification(n.id, "default"),
                    CardHit::Body | CardHit::Action(_) => {}
                    CardHit::Close => {
                        self.remove_notification(n.id);
                        self.notification_closed(n.id, CloseReason::Dismissed);
                    }
                }
            }
            None => {}
        }
    }

    /// Rodinha em cima da Central: rola a lista.
    pub fn action_center_scroll(&mut self, amount: f64) {
        let list = self.center_notifications();
        let apps: Vec<&str> = list.iter().map(|n| n.app_name.as_str()).collect();
        let heights: Vec<i32> = list
            .iter()
            .map(|n| card_layout(CARD_W, false, !n.body.is_empty(), 0).height)
            .collect();
        let Some(Popup::ActionCenter(center)) = self.popup.as_mut() else {
            return;
        };
        let shape = layout(
            center.area.size.h,
            &entries(&apps),
            &heights,
            0,
            QUICK_ACTIONS.len(),
        );
        let step = (amount * 4.0) as i32;
        center.scroll = (center.scroll + step).clamp(0, max_scroll(&shape));
        self.dirty = true;
    }

    pub fn action_center_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let list = self.center_notifications();
        let times = self.center_times();
        let tiles: Vec<Tile> = QUICK_ACTIONS
            .iter()
            .map(|a| Tile {
                icon: a.icon(),
                label: a.label(),
                on: self.quick_action_on(*a),
                hover: false,
            })
            .collect();
        let focus_fixed = self.focus_assist_fixed();
        let Some(Popup::ActionCenter(center)) = &self.popup else {
            return;
        };
        let tile_states: Vec<bool> = tiles.iter().map(|t| t.on).collect();
        let key = format!(
            "{scale}|{}|{:?}|{}|{list:?}|{tile_states:?}|{focus_fixed}|{}",
            center.area.size.h, center.hover, center.scroll, self.theme_generation
        );
        let fresh = matches!(&center.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let cards: Vec<Card> = list
                .iter()
                .zip(&times)
                .map(|(n, time)| Card {
                    app_name: &n.app_name,
                    icon: None,
                    summary: &n.summary,
                    body: &n.body,
                    time: Some(time),
                    buttons: Vec::new(),
                    hover: None,
                    toast: false,
                })
                .collect();
            let view = View {
                height: center.area.size.h,
                apps: list.iter().map(|n| n.app_name.as_str()).collect(),
                cards,
                scroll: center.scroll,
                tiles,
                focus_fixed,
                hover: center.hover,
            };
            let drawn = drawing::render(&mut self.text, &self.config.theme, scale, &view);
            if let Some(Popup::ActionCenter(center)) = self.popup.as_mut() {
                center.drawn = Some((key, drawn));
            }
        }
        let Some(Popup::ActionCenter(center)) = &self.popup else {
            return;
        };
        let Some((_, drawn)) = &center.drawn else {
            return;
        };
        let (loc, drawn) = (center.area.loc, drawn.clone());
        self.piece_elements(renderer, "action center", &drawn, loc, scale, out);
    }
}
