//! O painel da bateria do Windows 10 (o clique no ícone da bateria do painel): a
//! porcentagem grande, o tempo restante ou "Charging", e o link "Battery settings".
//! O estado vem do `Clover::system` (lido a cada 5 s em `system_status.rs`).

use clover_draw::panel::battery::{HEIGHT, SETTINGS, WIDTH, render};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use crate::popups::Popup;
use crate::render::CloverElement;
use crate::state::Clover;

pub struct BatteryFlyout {
    pub area: Rectangle<i32, Logical>,
    settings_hover: bool,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

impl BatteryFlyout {
    /// O mouse está no link "Battery settings"?
    fn over_settings(&self, p: Point<f64, Logical>) -> bool {
        let [x, y, w, h] = SETTINGS;
        let link = Rectangle::new((self.area.loc.x + x, self.area.loc.y + y).into(), (w, h).into());
        link.to_f64().contains(p)
    }
}

impl Clover {
    pub fn open_battery_flyout(&mut self) {
        self.close_popups();
        if self.system.battery.is_none() {
            return;
        }
        let area = self.popup_area_at_right(WIDTH, HEIGHT);
        self.popup = Some(Popup::Battery(BatteryFlyout {
            area,
            settings_hover: false,
            drawn: None,
        }));
        self.dirty = true;
    }

    pub fn battery_flyout_motion(&mut self, p: Point<f64, Logical>) {
        if let Some(Popup::Battery(flyout)) = self.popup.as_mut() {
            let hover = flyout.over_settings(p);
            if hover != flyout.settings_hover {
                flyout.settings_hover = hover;
                self.dirty = true;
            }
        }
    }

    pub fn battery_flyout_press(&mut self, p: Point<f64, Logical>, button: u32) {
        let Some(Popup::Battery(flyout)) = &self.popup else {
            return;
        };
        if button == crate::input::BTN_LEFT && flyout.over_settings(p) {
            self.close_popups();
            // Ainda não há página de energia: a de tela é a mais perto.
            self.spawn("clover-settings display");
        }
    }

    pub fn battery_flyout_elements(
        &mut self,
        renderer: &mut GlesRenderer,
        scale: f64,
        out: &mut Vec<CloverElement>,
    ) {
        let Some(battery) = self.system.battery else {
            return;
        };
        let status = clover_system::battery::battery_status_text(&battery);
        let Clover {
            popup,
            config,
            theme_generation,
            ..
        } = self;
        let Some(Popup::Battery(flyout)) = popup.as_mut() else {
            return;
        };
        let key = format!(
            "{scale}|{}|{}|{status:?}|{}|{theme_generation}",
            battery.percent, battery.plugged, flyout.settings_hover
        );
        let fresh = matches!(&flyout.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let list = render(
                &config.theme,
                scale,
                battery.percent,
                battery.plugged,
                status.as_deref(),
                flyout.settings_hover,
            );
            flyout.drawn = Some((key, list));
        }
        let Some((_, list)) = &flyout.drawn else {
            return;
        };
        let loc = flyout.area.loc;
        let list = list.clone();
        self.piece_elements(renderer, "battery", &list, loc, scale, out);
    }
}
