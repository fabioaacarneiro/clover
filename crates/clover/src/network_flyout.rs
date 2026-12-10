//! O painel de rede do Windows 10 (o clique esquerdo no ícone de rede do painel):
//! as redes Wi-Fi, conectar e desconectar, a senha digitada no próprio painel e os
//! botões rápidos Wi-Fi e Airplane mode.
//!
//! Tudo o que fala com o `nmcli` roda numa thread (leva um instante, e conectar leva
//! segundos): cada trabalho termina lendo o estado de novo e mandando um
//! `NetworkReport` pelo canal do laço de eventos (`init`). A tela não trava.
//!
//! A senha fica só na memória do painel, aparece como pontos e vai ao `nmcli` pela
//! entrada padrão (ver `clover_system::network::connect_wifi`); fechar o painel a
//! descarta.

use clover_draw::panel::network::{self as drawing, Detail, Hit, List, Row, View, WIDTH};
use clover_system::network::WifiNetwork;
use smithay::{
    backend::renderer::gles::GlesRenderer,
    input::keyboard::Keysym,
    reexports::calloop::{EventLoop, channel},
    utils::{Logical, Point, Rectangle},
};

use crate::backend::CalloopData;
use crate::popups::Popup;
use crate::render::CloverElement;
use crate::state::Clover;

/// O que uma leitura do estado da rede traz (feita numa thread).
pub struct NetworkReport {
    pub networks: Vec<WifiNetwork>,
    pub known: Vec<String>,
    pub wifi_on: bool,
    pub airplane: bool,
    /// O NetworkManager existe.
    pub available: bool,
    /// O trabalho que terminou (conectar, desligar o Wi-Fi...) deu certo.
    pub ok: bool,
}

pub struct NetworkFlyout {
    pub area: Rectangle<i32, Logical>,
    /// `None` enquanto a primeira leitura não chega ("Searching for networks...").
    report: Option<NetworkReport>,
    /// A rede aberta (índice na lista já ordenada).
    expanded: Option<usize>,
    /// O campo da senha aberto, com o que já foi digitado.
    password: Option<String>,
    /// A última tentativa de conectar falhou.
    error: bool,
    /// Conectando nesta rede (em segundo plano).
    connecting: Option<String>,
    hover: Option<Hit>,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

/// A ordem do Windows: a rede em uso primeiro, depois a de sinal mais forte. Redes
/// sem nome (escondidas) saem, e um nome repetido (vários roteadores) fica uma vez só.
pub fn sort_networks(mut networks: Vec<WifiNetwork>) -> Vec<WifiNetwork> {
    networks.retain(|n| !n.ssid.is_empty());
    networks.sort_by(|a, b| b.in_use.cmp(&a.in_use).then(b.signal.cmp(&a.signal)));
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for network in networks {
        if !seen.contains(&network.ssid) {
            seen.push(network.ssid.clone());
            out.push(network);
        }
    }
    out
}

/// Lê tudo o que o painel mostra (roda numa thread).
fn read_report(ok: bool) -> NetworkReport {
    use clover_system::network;
    NetworkReport {
        networks: sort_networks(network::wifi_networks()),
        known: network::known_networks(),
        wifi_on: network::wifi_enabled(),
        airplane: network::airplane_mode(),
        available: network::available(),
        ok,
    }
}

/// Liga o canal por onde chegam as leituras e os resultados.
pub fn init(event_loop: &mut EventLoop<CalloopData>, state: &mut Clover) {
    let (sender, receiver) = channel::channel::<NetworkReport>();
    state.network_results = Some(sender);
    let result = event_loop.handle().insert_source(receiver, |event, _, data| {
        if let channel::Event::Msg(report) = event {
            data.state.network_report(report);
        }
    });
    if let Err(e) = result {
        tracing::warn!("network flyout: {e}");
    }
}

impl NetworkFlyout {
    fn rows(&self) -> Vec<Row> {
        let Some(report) = &self.report else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for network in report.networks.iter().take(drawing::MAX_ROWS) {
            rows.push(Row {
                name: network.ssid.clone(),
                signal: network.signal,
                secured: network.secured,
                connected: network.in_use,
            });
        }
        rows
    }

    /// O que o desenho precisa saber, a partir do estado.
    fn view(&self) -> View {
        let (wifi_on, airplane) = match &self.report {
            Some(r) => (r.wifi_on, r.airplane),
            None => (true, false),
        };
        let list = match &self.report {
            None => List::Searching,
            Some(r) if !r.available => List::Unavailable,
            Some(r) if !r.wifi_on || r.airplane => List::WifiOff,
            Some(_) => List::Networks(self.rows()),
        };
        let detail = if self.connecting.is_some() {
            Detail::Connecting
        } else if let Some(password) = &self.password {
            Detail::Password {
                length: password.chars().count(),
                error: self.error,
            }
        } else {
            Detail::Button
        };
        let expanded = match list {
            List::Networks(_) => self.expanded.map(|i| (i, detail)),
            _ => None,
        };
        View {
            list,
            expanded,
            wifi_on,
            airplane,
            hover: self.hover,
        }
    }

    /// A rede aberta.
    fn expanded_network(&self) -> Option<&WifiNetwork> {
        let report = self.report.as_ref()?;
        report.networks.get(self.expanded?)
    }
}

impl Clover {
    fn network_flyout_mut(&mut self) -> Option<&mut NetworkFlyout> {
        match self.popup.as_mut() {
            Some(Popup::Network(flyout)) => Some(flyout),
            _ => None,
        }
    }

    pub fn open_network_flyout(&mut self) {
        self.close_popups();
        self.popup = Some(Popup::Network(NetworkFlyout {
            area: Rectangle::default(),
            report: None,
            expanded: None,
            password: None,
            error: false,
            connecting: None,
            hover: None,
            drawn: None,
        }));
        self.network_flyout_resized();
        self.network_job(|| true);
    }

    /// Roda `job` numa thread e, quando terminar, lê o estado de novo e manda ao
    /// painel (`job` devolve se deu certo).
    fn network_job(&self, job: impl FnOnce() -> bool + Send + 'static) {
        let Some(sender) = self.network_results.clone() else {
            return;
        };
        std::thread::spawn(move || {
            let ok = job();
            let _ = sender.send(read_report(ok));
        });
    }

    /// Chegou uma leitura (ou o fim de um trabalho).
    fn network_report(&mut self, report: NetworkReport) {
        // O ícone do painel muda na hora, sem esperar a leitura de 5 s.
        self.system.airplane = report.airplane;
        self.dirty = true;
        let Some(flyout) = self.network_flyout_mut() else {
            return;
        };
        if let Some(ssid) = flyout.connecting.take() {
            if report.ok {
                flyout.expanded = None;
                flyout.password = None;
                flyout.error = false;
            } else {
                // Senha errada (ou rede fora de alcance): volta ao campo, vazio.
                flyout.password = Some(String::new());
                flyout.error = true;
                tracing::info!("network: can't connect to {ssid}");
            }
            // A ordem pode ter mudado: a rede aberta é procurada pelo nome.
            let index = report.networks.iter().position(|n| n.ssid == ssid);
            if flyout.expanded.is_some() {
                flyout.expanded = index;
            }
        } else if let Some(open) = flyout.expanded_network().map(|n| n.ssid.clone()) {
            flyout.expanded = report.networks.iter().position(|n| n.ssid == open);
        }
        flyout.report = Some(report);
        self.network_flyout_resized();
    }

    /// A altura muda com a lista e a rede aberta: o painel continua encostado no
    /// canto, acima do painel.
    fn network_flyout_resized(&mut self) {
        let Some(height) = self
            .network_flyout_mut()
            .map(|f| drawing::layout(&f.view()).height)
        else {
            return;
        };
        let area = self.popup_area_at_right(WIDTH, height);
        if let Some(flyout) = self.network_flyout_mut() {
            flyout.area = area;
        }
        self.dirty = true;
    }

    /// A parte do painel em `p` (na tela).
    fn network_hit(&self, p: Point<f64, Logical>) -> Option<Hit> {
        let Some(Popup::Network(flyout)) = &self.popup else {
            return None;
        };
        let x = (p.x - flyout.area.loc.x as f64) as i32;
        let y = (p.y - flyout.area.loc.y as f64) as i32;
        drawing::hit_at(&drawing::layout(&flyout.view()), x, y)
    }

    pub fn network_flyout_motion(&mut self, p: Point<f64, Logical>) {
        let hit = self.network_hit(p);
        if let Some(flyout) = self.network_flyout_mut()
            && flyout.hover != hit
        {
            flyout.hover = hit;
            self.dirty = true;
        }
    }

    pub fn network_flyout_press(&mut self, p: Point<f64, Logical>, button: u32) {
        if button != crate::input::BTN_LEFT {
            return;
        }
        match self.network_hit(p) {
            Some(Hit::Row(i)) => self.network_toggle_row(i),
            Some(Hit::RowButton) => self.network_row_button(),
            Some(Hit::Next) => self.network_submit_password(),
            Some(Hit::Cancel) => self.network_cancel_password(),
            Some(Hit::Settings) => {
                self.close_popups();
                self.spawn("clover-settings network");
            }
            Some(Hit::Wifi) => self.network_toggle_wifi(),
            Some(Hit::Airplane) => self.network_toggle_airplane(),
            Some(Hit::Field) | None => {}
        }
    }

    /// Abre a rede `i` (ou fecha, se já estava aberta).
    fn network_toggle_row(&mut self, i: usize) {
        let Some(flyout) = self.network_flyout_mut() else {
            return;
        };
        if flyout.connecting.is_some() {
            return;
        }
        flyout.expanded = if flyout.expanded == Some(i) { None } else { Some(i) };
        flyout.password = None;
        flyout.error = false;
        self.network_flyout_resized();
    }

    /// "Connect" ou "Disconnect" na rede aberta.
    fn network_row_button(&mut self) {
        let Some(flyout) = self.network_flyout_mut() else {
            return;
        };
        let Some(network) = flyout.expanded_network().cloned() else {
            return;
        };
        if network.in_use {
            let ssid = network.ssid.clone();
            self.network_job(move || clover_system::network::disconnect_wifi(&ssid));
            return;
        }
        let known = flyout
            .report
            .as_ref()
            .is_some_and(|r| r.known.contains(&network.ssid));
        if network.secured && !known {
            // Rede protegida e desconhecida: pede a senha no próprio painel.
            flyout.password = Some(String::new());
            flyout.error = false;
            self.network_flyout_resized();
            return;
        }
        self.network_connect(network.ssid, String::new());
    }

    fn network_connect(&mut self, ssid: String, password: String) {
        let Some(flyout) = self.network_flyout_mut() else {
            return;
        };
        flyout.connecting = Some(ssid.clone());
        flyout.error = false;
        self.network_flyout_resized();
        self.network_job(move || clover_system::network::connect_wifi(&ssid, &password));
    }

    /// "Next" ou Enter no campo da senha.
    fn network_submit_password(&mut self) {
        let Some(flyout) = self.network_flyout_mut() else {
            return;
        };
        let Some(ssid) = flyout.expanded_network().map(|n| n.ssid.clone()) else {
            return;
        };
        let Some(password) = flyout.password.take() else {
            return;
        };
        if password.is_empty() {
            flyout.password = Some(password);
            return;
        }
        self.network_connect(ssid, password);
    }

    /// "Cancel" ou Esc no campo da senha: volta ao botão "Connect".
    fn network_cancel_password(&mut self) {
        if let Some(flyout) = self.network_flyout_mut() {
            flyout.password = None;
            flyout.error = false;
        }
        self.network_flyout_resized();
    }

    fn network_toggle_wifi(&mut self) {
        let Some(flyout) = self.network_flyout_mut() else {
            return;
        };
        let Some(report) = &flyout.report else {
            return;
        };
        let turn_on = !report.wifi_on || report.airplane;
        let airplane = report.airplane;
        flyout.expanded = None;
        flyout.password = None;
        self.network_job(move || {
            // Ligar o Wi-Fi com o modo avião ligado desliga o modo avião (como no
            // Windows, que liga só o Wi-Fi; aqui os rádios voltam juntos).
            if airplane && turn_on {
                return clover_system::network::set_airplane_mode(false);
            }
            clover_system::network::set_wifi_enabled(turn_on)
        });
    }

    pub fn network_toggle_airplane(&mut self) {
        let on = !self.system.airplane;
        self.system.airplane = on;
        if let Some(flyout) = self.network_flyout_mut() {
            flyout.expanded = None;
            flyout.password = None;
            if let Some(report) = flyout.report.as_mut() {
                report.airplane = on;
            }
        }
        // Sem o painel aberto (botão rápido da Central de Ações), o estado chega
        // pela leitura de 5 s; com ele, pelo canal.
        self.network_job(move || clover_system::network::set_airplane_mode(on));
        self.network_flyout_resized();
        self.dirty = true;
    }

    /// Uma tecla com o painel de rede aberto. Só o campo da senha usa teclas: Enter
    /// conecta, Esc cancela, Backspace apaga. Devolve se a tecla foi usada.
    pub fn network_flyout_key(&mut self, sym: Keysym, character: Option<char>) -> bool {
        let field_open = self.network_flyout_mut().is_some_and(|f| f.password.is_some());
        if !field_open {
            return false;
        }
        match sym {
            Keysym::Return | Keysym::KP_Enter => self.network_submit_password(),
            Keysym::Escape => self.network_cancel_password(),
            Keysym::BackSpace => self.network_edit_password(|password| {
                password.pop();
            }),
            _ => {
                let Some(c) = character.filter(|c| !c.is_control()) else {
                    return false;
                };
                self.network_edit_password(|password| password.push(c));
            }
        }
        true
    }

    fn network_edit_password(&mut self, edit: impl FnOnce(&mut String)) {
        if let Some(password) = self.network_flyout_mut().and_then(|f| f.password.as_mut()) {
            edit(password);
            self.dirty = true;
        }
    }

    pub fn network_flyout_elements(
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
        let Some(Popup::Network(flyout)) = popup.as_mut() else {
            return;
        };
        let view = flyout.view();
        // A chave tem o tamanho da senha (pelo `View`), nunca o texto dela.
        let key = format!("{scale}|{view:?}|{theme_generation}");
        let fresh = matches!(&flyout.drawn, Some((k, _)) if *k == key);
        if !fresh {
            let list = drawing::render(text, &config.theme, scale, &view);
            flyout.drawn = Some((key, list));
        }
        let Some((_, list)) = &flyout.drawn else {
            return;
        };
        let loc = flyout.area.loc;
        let list = list.clone();
        self.piece_elements(renderer, "network", &list, loc, scale, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn network(ssid: &str, signal: u8, in_use: bool) -> WifiNetwork {
        WifiNetwork {
            ssid: ssid.to_string(),
            signal,
            secured: true,
            in_use,
        }
    }

    #[test]
    fn in_use_first_then_by_signal_without_repeats() {
        let sorted = sort_networks(vec![
            network("Cafe", 45, false),
            network("", 99, false),
            network("Office", 60, false),
            network("Home", 30, true),
            network("Office", 20, false),
        ]);
        let names: Vec<&str> = sorted.iter().map(|n| n.ssid.as_str()).collect();
        assert_eq!(names, ["Home", "Office", "Cafe"]);
        assert_eq!(sorted[1].signal, 60);
    }
}
