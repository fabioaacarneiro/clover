//! Os painéis que abrem a partir do painel (barra de tarefas): controle de volume,
//! painel de rede, painel da bateria, menus dos ícones de sistema, a caixinha dos
//! ícones escondidos e a Central de Ações.
//!
//! Só um fica aberto por vez (como no Windows 10): eles moram num único campo,
//! `Clover::popup`, e abrir um troca o que estava lá. O calendário e o menu Iniciar
//! continuam com campo próprio, mas `close_popups` fecha tudo junto.
//!
//! Cada painel tem o seu arquivo (`volume_flyout.rs`, `network_flyout.rs`...); aqui
//! fica só a "central de despacho": quem está aberto, se o mouse está em cima, e
//! repassar cliques, movimentos, teclas e o desenho para o painel certo.

use smithay::{
    backend::renderer::gles::GlesRenderer,
    utils::{Logical, Point, Rectangle},
};

use crate::panel::Slot;
use crate::render::CloverElement;
use crate::state::Clover;

/// O painel aberto.
pub enum Popup {
    Volume(crate::volume_flyout::VolumeFlyout),
    Network(crate::network_flyout::NetworkFlyout),
    Battery(crate::battery_flyout::BatteryFlyout),
    SystemMenu(crate::system_menu::SystemMenu),
    TrayOverflow(crate::tray_overflow::TrayOverflow),
    ActionCenter(crate::action_center::ActionCenter),
}

impl Popup {
    /// Onde ele está na tela.
    pub fn area(&self) -> Rectangle<i32, Logical> {
        match self {
            Popup::Volume(f) => f.area,
            Popup::Network(f) => f.area,
            Popup::Battery(f) => f.area,
            Popup::SystemMenu(m) => m.area,
            Popup::TrayOverflow(o) => o.area,
            Popup::ActionCenter(c) => c.area,
        }
    }

    /// O item do painel que abre (e fecha) este painel.
    pub fn opener(&self) -> Slot {
        match self {
            Popup::Volume(_) => Slot::Volume,
            Popup::Network(_) => Slot::Network,
            Popup::Battery(_) => Slot::Battery,
            Popup::SystemMenu(m) => m.opener,
            Popup::TrayOverflow(_) => Slot::TrayOverflow,
            Popup::ActionCenter(_) => Slot::Notifications,
        }
    }
}

impl Clover {
    /// Fecha tudo o que abre a partir do painel: o painel aberto, o calendário, o
    /// menu Iniciar e o menu de um app da bandeja.
    pub fn close_popups(&mut self) {
        if self.popup.take().is_some() {
            self.dirty = true;
        }
        if self.calendar.take().is_some() {
            self.dirty = true;
        }
        if self.start_menu.open {
            self.close_start_menu();
        }
        self.close_tray_menu();
    }

    /// Há algo aberto a partir do painel?
    pub fn anything_open(&self) -> bool {
        self.popup.is_some() || self.calendar.is_some() || self.start_menu.open || self.tray.menu.is_some()
    }

    /// O item do painel que abriu o que está aberto (clicar nele de novo fecha).
    pub fn open_opener(&self) -> Option<Slot> {
        if let Some(popup) = &self.popup {
            return Some(popup.opener());
        }
        if self.calendar.is_some() {
            return Some(Slot::Clock);
        }
        if self.start_menu.open {
            return Some(Slot::Start);
        }
        None
    }

    /// O mouse está em cima do painel aberto?
    pub fn over_popup(&self, p: Point<f64, Logical>) -> bool {
        self.popup.as_ref().is_some_and(|f| f.area().to_f64().contains(p))
    }

    /// Clique com um painel aberto: dentro dele, o painel trata; fora, fecha (o clique
    /// não chega a nenhuma janela).
    pub fn popup_press(&mut self, p: Point<f64, Logical>, button: u32) {
        if !self.over_popup(p) {
            self.close_popups();
            return;
        }
        match &self.popup {
            Some(Popup::Volume(_)) => self.volume_flyout_press(p, button),
            Some(Popup::Network(_)) => self.network_flyout_press(p, button),
            Some(Popup::Battery(_)) => self.battery_flyout_press(p, button),
            Some(Popup::SystemMenu(_)) => self.system_menu_press(p),
            Some(Popup::TrayOverflow(_)) => self.tray_overflow_press(p, button),
            Some(Popup::ActionCenter(_)) => self.action_center_press(p, button),
            None => {}
        }
    }

    pub fn popup_release(&mut self) {
        if let Some(Popup::Volume(_)) = &self.popup {
            self.volume_flyout_release();
        }
    }

    pub fn popup_motion(&mut self, p: Point<f64, Logical>) {
        match &self.popup {
            Some(Popup::Volume(_)) => self.volume_flyout_motion(p),
            Some(Popup::Network(_)) => self.network_flyout_motion(p),
            Some(Popup::Battery(_)) => self.battery_flyout_motion(p),
            Some(Popup::SystemMenu(_)) => self.system_menu_motion(p),
            Some(Popup::TrayOverflow(_)) => self.tray_overflow_motion(p),
            Some(Popup::ActionCenter(_)) => self.action_center_motion(p),
            None => {}
        }
    }

    /// Rodinha do mouse em cima do painel aberto. Devolve se foi usada.
    pub fn popup_scroll(&mut self, amount: f64) -> bool {
        match &self.popup {
            Some(Popup::Volume(_)) => self.volume_scroll(amount),
            Some(Popup::ActionCenter(_)) => self.action_center_scroll(amount),
            _ => return false,
        }
        true
    }

    /// Uma tecla com um painel aberto. Esc fecha tudo; o resto vai para o painel
    /// (o de rede usa para a senha). Devolve se a tecla foi usada.
    pub fn popup_key(&mut self, sym: smithay::input::keyboard::Keysym, character: Option<char>) -> bool {
        // O campo da senha do painel de rede vem antes (lá, Esc só fecha o campo).
        if self.network_flyout_key(sym, character) {
            return true;
        }
        if sym == smithay::input::keyboard::Keysym::Escape
            && (self.popup.is_some() || self.calendar.is_some())
        {
            self.close_popups();
            return true;
        }
        false
    }

    /// O desenho do painel aberto.
    pub fn popup_elements(&mut self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<CloverElement>) {
        match &self.popup {
            Some(Popup::Volume(_)) => self.volume_flyout_elements(renderer, scale, out),
            Some(Popup::Network(_)) => self.network_flyout_elements(renderer, scale, out),
            Some(Popup::Battery(_)) => self.battery_flyout_elements(renderer, scale, out),
            Some(Popup::SystemMenu(_)) => self.system_menu_elements(renderer, scale, out),
            Some(Popup::TrayOverflow(_)) => self.tray_overflow_elements(renderer, scale, out),
            Some(Popup::ActionCenter(_)) => self.action_center_elements(renderer, scale, out),
            None => {}
        }
    }

    /// Onde abre um menu de `width`×`height` a partir de um clique no painel: acima do
    /// painel (ou abaixo, com o painel no alto), começando no x do clique, sem passar
    /// da borda do monitor.
    pub fn panel_menu_area(
        &self,
        anchor: Point<f64, Logical>,
        width: i32,
        height: i32,
    ) -> Rectangle<i32, Logical> {
        let output = self.space.outputs().find_map(|o| {
            let geo = self.space.output_geometry(o)?;
            geo.to_f64().contains(anchor).then_some(geo)
        });
        let Some(screen) = output else {
            return Rectangle::new(
                (anchor.x as i32, anchor.y as i32 - height).into(),
                (width, height).into(),
            );
        };
        let x = (anchor.x as i32)
            .min(screen.loc.x + screen.size.w - width)
            .max(screen.loc.x);
        let y = match self.panel_rect(screen) {
            Some(panel) if panel.loc.y > screen.loc.y => panel.loc.y - height,
            Some(panel) => panel.loc.y + panel.size.h,
            None => anchor.y as i32 - height,
        };
        Rectangle::new((x, y).into(), (width, height).into())
    }

    /// Onde abre um painel de `width`×`height` encostado no canto direito da área de
    /// trabalho, acima do painel (ou embaixo dele, com o painel no alto).
    pub fn popup_area_at_right(&self, width: i32, height: i32) -> Rectangle<i32, Logical> {
        let work = self.work_area_at(self.pointer_location);
        let x = work.loc.x + work.size.w - width;
        let y = match self.config.panel.position {
            clover_config::PanelPosition::Top => work.loc.y,
            _ => work.loc.y + work.size.h - height,
        };
        Rectangle::new((x, y).into(), (width, height).into())
    }
}
