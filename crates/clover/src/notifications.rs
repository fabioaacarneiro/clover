//! As notificações dos apps (decisão D26): o servidor (`clover-notify`) recebe os
//! pedidos pelo D-Bus numa thread e os manda pelo canal do laço de eventos; aqui elas
//! são guardadas (no máximo 100, só na memória) e mostradas como avisos no canto da
//! tela, empilhados (até 3, o mais novo embaixo).
//!
//! Cada aviso some depois do tempo (o do app, ou `notifications.timeout`); com o mouse
//! em cima, o tempo recomeça. Um relógio de 250 ms tira os vencidos, mas só fica
//! ligado enquanto há aviso na tela (parado, não gasta nada). Com o Focus assist
//! ligado, só as notificações críticas viram aviso; as outras vão direto para a
//! Central de Ações (`action_center.rs`).

use std::time::{Duration, Instant};

use clover_draw::Pixmap;
use clover_draw::panel::toast::{Card, CardHit, ICON, TOAST_W, card_hit, card_layout, render_toast};
use clover_notify::{CloseReason, Notification, NotifyEvent, NotifyServer, Urgency};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    reexports::calloop::{
        EventLoop, LoopHandle, channel,
        timer::{TimeoutAction, Timer},
    },
    utils::{Logical, Point, Rectangle},
};

use crate::backend::CalloopData;
use crate::render::CloverElement;
use crate::state::Clover;

/// Quantas notificações guardar (as mais velhas saem).
const KEEP: usize = 100;
/// Quantos avisos na tela ao mesmo tempo.
const MAX_TOASTS: usize = 3;
/// Espaço entre os avisos e da borda da área de trabalho.
const GAP: i32 = 12;
/// De quanto em quanto tempo conferir os avisos vencidos.
const TICK: Duration = Duration::from_millis(250);
/// Primeiro número das notificações do próprio clover (as dos apps vêm do servidor,
/// a partir de 1): assim os números nunca se encontram.
const LOCAL_FIRST_ID: u32 = 0x8000_0000;

/// Uma notificação guardada, com a hora em que chegou ("14:05").
pub struct Stored {
    pub notification: Notification,
    pub time: String,
}

/// Um aviso na tela.
struct Toast {
    id: u32,
    /// O tempo total (`None` = só some quando o usuário fecha).
    duration: Option<Duration>,
    /// Quando some.
    until: Option<Instant>,
    drawn: Option<(String, clover_draw::draw_list::DrawList)>,
}

#[derive(Default)]
pub struct NotificationsState {
    server: Option<NotifyServer>,
    /// A mais velha primeiro.
    pub stored: Vec<Stored>,
    toasts: Vec<Toast>,
    /// Há notificação que o usuário ainda não viu (o ícone do painel fica cheio).
    pub unread: bool,
    /// O aviso e a parte com o mouse em cima.
    hover: Option<(u32, CardHit)>,
    /// O relógio dos avisos está ligado.
    ticking: bool,
    /// Para ligar o relógio quando chega um aviso.
    handle: Option<LoopHandle<'static, CalloopData>>,
    /// O número da próxima notificação do próprio clover (0 = ainda nenhuma).
    next_local: u32,
    /// As notificações do clover e o recorte que o clique nelas abre.
    local_snips: std::collections::HashMap<u32, std::path::PathBuf>,
}

/// Liga o servidor (junto com a bandeja: sessão de verdade ou `CLOVER_TRAY=1`).
pub fn start(event_loop: &mut EventLoop<'static, CalloopData>, state: &mut Clover) {
    let (sender, receiver) = channel::channel::<NotifyEvent>();
    let sender = std::sync::Mutex::new(sender);
    let server = NotifyServer::start(None, move |event| {
        let sender = sender.lock().unwrap_or_else(|e| e.into_inner());
        let _ = sender.send(event);
    });
    let server = match server {
        Ok(server) => server,
        Err(e) => {
            tracing::warn!("notifications: {e}");
            return;
        }
    };
    let result = event_loop.handle().insert_source(receiver, |event, _, data| {
        if let channel::Event::Msg(event) = event {
            data.state.notification_event(event);
        }
    });
    if let Err(e) = result {
        tracing::warn!("notifications: {e}");
        return;
    }
    state.notifications.server = Some(server);
    state.notifications.handle = Some(event_loop.handle());
    tracing::info!("notifications: server started");
}

impl Clover {
    fn notification_event(&mut self, event: NotifyEvent) {
        match event {
            NotifyEvent::New(notification) => self.notification_arrived(notification),
            NotifyEvent::Closed(id) => {
                self.remove_notification(id);
                self.notification_closed(id, CloseReason::ByApp);
            }
        }
        self.dirty = true;
    }

    fn notification_arrived(&mut self, notification: Notification) {
        let id = notification.id;
        let urgency = notification.urgency;
        let duration = clover_notify::rules::timeout_for(
            notification.expire_timeout,
            self.config.notifications.timeout,
            urgency,
        );
        let time = chrono::Local::now().format("%H:%M").to_string();
        let state = &mut self.notifications;
        // A troca de uma notificação antiga (mesmo número) fica no lugar dela.
        state.stored.retain(|s| s.notification.id != id);
        state.stored.push(Stored { notification, time });
        if state.stored.len() > KEEP {
            state.stored.remove(0);
        }
        let center_open = matches!(self.popup, Some(crate::popups::Popup::ActionCenter(_)));
        if center_open {
            // A Central aberta já mostra a notificação: nada de aviso.
            return;
        }
        self.notifications.unread = true;
        let quiet = self.config.notifications.focus_assist && urgency != Urgency::Critical;
        if quiet {
            return;
        }
        let state = &mut self.notifications;
        state.toasts.retain(|t| t.id != id);
        state.toasts.push(Toast {
            id,
            duration,
            until: duration.map(|d| Instant::now() + d),
            drawn: None,
        });
        if state.toasts.len() > MAX_TOASTS {
            // O mais velho sai da tela (continua na Central).
            state.toasts.remove(0);
        }
        self.start_toast_ticker();
    }

    /// Liga o relógio dos avisos (se ainda não estiver ligado).
    fn start_toast_ticker(&mut self) {
        let state = &mut self.notifications;
        if state.ticking {
            return;
        }
        let Some(handle) = state.handle.clone() else {
            return;
        };
        state.ticking = true;
        let result = handle.insert_source(Timer::from_duration(TICK), |_, _, data| {
            if data.state.toasts_tick() {
                TimeoutAction::ToDuration(TICK)
            } else {
                data.state.notifications.ticking = false;
                TimeoutAction::Drop
            }
        });
        if result.is_err() {
            self.notifications.ticking = false;
        }
    }

    /// Tira os avisos vencidos. Devolve se ainda há aviso (o relógio continua).
    fn toasts_tick(&mut self) -> bool {
        let now = Instant::now();
        let hovered = self.notifications.hover.map(|(id, _)| id);
        let before = self.notifications.toasts.len();
        for toast in &mut self.notifications.toasts {
            // Com o mouse em cima, o tempo recomeça.
            if Some(toast.id) == hovered {
                toast.until = toast.duration.map(|d| now + d);
            }
        }
        self.notifications
            .toasts
            .retain(|t| t.until.is_none_or(|until| until > now));
        if self.notifications.toasts.len() != before {
            self.dirty = true;
        }
        !self.notifications.toasts.is_empty()
    }

    /// Esconde todos os avisos (a Central abriu): as notificações continuam guardadas.
    pub fn hide_toasts(&mut self) {
        self.notifications.toasts.clear();
        self.notifications.hover = None;
        self.dirty = true;
    }

    /// Tira a notificação da lista e da tela.
    pub fn remove_notification(&mut self, id: u32) {
        let state = &mut self.notifications;
        if let Some(snip) = state.local_snips.remove(&id) {
            let _ = std::fs::remove_file(snip);
        }
        state.stored.retain(|s| s.notification.id != id);
        state.toasts.retain(|t| t.id != id);
        if state.hover.is_some_and(|(hovered, _)| hovered == id) {
            state.hover = None;
        }
        self.dirty = true;
    }

    /// Uma notificação do próprio clover (não passa pelo D-Bus; aparece mesmo sem o
    /// servidor ligado). O clique nela grava e abre o recorte `snip` (ver `snip.rs`).
    pub fn add_local_notification(&mut self, summary: &str, body: &str, snip: std::path::PathBuf) {
        let state = &mut self.notifications;
        state.next_local = state.next_local.max(LOCAL_FIRST_ID) + 1;
        let id = state.next_local;
        state.local_snips.insert(id, snip.clone());
        if state.handle.is_none() {
            state.handle = Some(self.loop_handle.clone());
        }
        let notification = Notification {
            id,
            app_name: "Screen snip".into(),
            icon: snip.to_string_lossy().into_owned(),
            summary: summary.into(),
            body: body.into(),
            actions: vec![("default".into(), String::new())],
            urgency: Urgency::Normal,
            expire_timeout: -1,
        };
        self.notification_arrived(notification);
        self.dirty = true;
    }

    /// Avisa o app que a notificação saiu (sinal `NotificationClosed`).
    pub fn notification_closed(&self, id: u32, reason: CloseReason) {
        // As do próprio clover não têm app para avisar.
        if id >= LOCAL_FIRST_ID {
            return;
        }
        if let Some(server) = &self.notifications.server {
            server.closed(id, reason);
        }
    }

    /// O usuário escolheu a ação `key` (o corpo do aviso é `default`): o app é avisado
    /// e a notificação sai.
    pub fn invoke_notification(&mut self, id: u32, key: &str) {
        if let Some(snip) = self.notifications.local_snips.remove(&id) {
            self.save_and_open_snip(&snip);
        } else if let Some(server) = &self.notifications.server {
            server.invoked(id, key);
        }
        self.remove_notification(id);
        self.notification_closed(id, CloseReason::Dismissed);
    }

    /// A notificação guardada com o número `id`.
    pub fn stored_notification(&self, id: u32) -> Option<&Notification> {
        let stored = self
            .notifications
            .stored
            .iter()
            .find(|s| s.notification.id == id)?;
        Some(&stored.notification)
    }

    /// O ícone de uma notificação: caminho de arquivo ou nome do tema.
    pub fn notification_icon(&mut self, icon: &str, px: u32) -> Option<Pixmap> {
        if icon.is_empty() {
            return None;
        }
        let path = icon.strip_prefix("file://").unwrap_or(icon);
        if path.starts_with('/') {
            return clover_draw::image::load_icon(std::path::Path::new(path), px);
        }
        self.icon_by_name(icon, px)
    }

    /// Onde fica cada aviso (o mais novo embaixo), com a altura de cada um.
    fn toast_areas(&self) -> Vec<(u32, Rectangle<i32, Logical>)> {
        let work = self.work_area_at(self.pointer_location);
        let panel_on_top = self.config.panel.position == clover_config::PanelPosition::Top;
        let x = work.loc.x + work.size.w - TOAST_W - GAP;
        let mut out = Vec::new();
        let mut y_bottom = work.loc.y + work.size.h - GAP;
        let mut y_top = work.loc.y + GAP;
        // Do mais novo para o mais velho.
        for toast in self.notifications.toasts.iter().rev() {
            let Some(n) = self.stored_notification(toast.id) else {
                continue;
            };
            let height = card_layout(TOAST_W, true, !n.body.is_empty(), action_buttons(n).len()).height;
            let y = if panel_on_top {
                let y = y_top;
                y_top += height + GAP;
                y
            } else {
                y_bottom -= height;
                let y = y_bottom;
                y_bottom -= GAP;
                y
            };
            out.push((toast.id, Rectangle::new((x, y).into(), (TOAST_W, height).into())));
        }
        out
    }

    /// O aviso e a parte dele em `p`.
    fn toast_hit(&self, p: Point<f64, Logical>) -> Option<(u32, CardHit)> {
        for (id, area) in self.toast_areas() {
            if !area.to_f64().contains(p) {
                continue;
            }
            let n = self.stored_notification(id)?;
            let shape = card_layout(TOAST_W, true, !n.body.is_empty(), action_buttons(n).len());
            let x = (p.x - area.loc.x as f64) as i32;
            let y = (p.y - area.loc.y as f64) as i32;
            return card_hit(&shape, TOAST_W, x, y).map(|part| (id, part));
        }
        None
    }

    /// O mouse está em cima de um aviso? (O clique não passa para as janelas.)
    pub fn over_toast(&self, p: Point<f64, Logical>) -> bool {
        self.toast_areas()
            .iter()
            .any(|(_, area)| area.to_f64().contains(p))
    }

    pub fn toasts_motion(&mut self, p: Point<f64, Logical>) {
        let hover = self.toast_hit(p);
        if hover != self.notifications.hover {
            self.notifications.hover = hover;
            self.dirty = true;
        }
    }

    /// Clique num aviso: o corpo faz a ação `default` (se houver), um botão faz a sua
    /// ação e o × tira o aviso da tela (a notificação fica na Central).
    pub fn toasts_press(&mut self, p: Point<f64, Logical>, button: u32) {
        if button != crate::input::BTN_LEFT {
            return;
        }
        let Some((id, part)) = self.toast_hit(p) else {
            return;
        };
        let Some(n) = self.stored_notification(id) else {
            return;
        };
        let has_default = n.actions.iter().any(|(key, _)| key == "default");
        let buttons = action_buttons(n);
        match part {
            CardHit::Close => self.hide_toast(id),
            CardHit::Body if has_default => self.invoke_notification(id, "default"),
            CardHit::Body => self.hide_toast(id),
            CardHit::Action(i) => {
                if let Some((key, _)) = buttons.get(i) {
                    let key = key.clone();
                    self.invoke_notification(id, &key);
                }
            }
        }
    }

    fn hide_toast(&mut self, id: u32) {
        self.notifications.toasts.retain(|t| t.id != id);
        self.notifications.hover = None;
        self.dirty = true;
    }

    /// O desenho dos avisos.
    pub fn toast_elements(&mut self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<CloverElement>) {
        let icon_px = (ICON as f64 * scale).round() as u32;
        for (id, area) in self.toast_areas() {
            let Some(n) = self.stored_notification(id).cloned() else {
                continue;
            };
            let hover = match self.notifications.hover {
                Some((hovered, part)) if hovered == id => Some(part),
                _ => None,
            };
            let key = format!("{scale}|{hover:?}|{}|{n:?}", self.theme_generation);
            let fresh = self
                .notifications
                .toasts
                .iter()
                .any(|t| t.id == id && matches!(&t.drawn, Some((k, _)) if *k == key));
            if !fresh {
                let icon = self.notification_icon(&n.icon, icon_px);
                let buttons = action_buttons(&n);
                let card = Card {
                    app_name: &n.app_name,
                    icon: icon.as_ref(),
                    summary: &n.summary,
                    body: &n.body,
                    time: None,
                    buttons: buttons.iter().map(|(_, label)| label.as_str()).collect(),
                    hover,
                    toast: true,
                };
                let list = render_toast(&mut self.text, &self.config.theme, scale, &card);
                if let Some(toast) = self.notifications.toasts.iter_mut().find(|t| t.id == id) {
                    toast.drawn = Some((key, list));
                }
            }
            let Some(toast) = self.notifications.toasts.iter().find(|t| t.id == id) else {
                continue;
            };
            let Some((_, list)) = &toast.drawn else {
                continue;
            };
            let list = list.clone();
            self.piece_elements(renderer, &format!("toast {id}"), &list, area.loc, scale, out);
        }
    }
}

/// Os botões de ação de uma notificação (sem a `default`, que é o clique no corpo):
/// no máximo 3, como no Windows.
pub fn action_buttons(n: &Notification) -> Vec<(String, String)> {
    n.actions
        .iter()
        .filter(|(key, _)| key != "default")
        .take(3)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_not_a_button() {
        let n = Notification {
            id: 1,
            app_name: "Mail".into(),
            icon: String::new(),
            summary: "Hi".into(),
            body: String::new(),
            actions: vec![
                ("default".into(), "Open".into()),
                ("reply".into(), "Reply".into()),
                ("a".into(), "A".into()),
                ("b".into(), "B".into()),
                ("c".into(), "C".into()),
            ],
            urgency: Urgency::Normal,
            expire_timeout: -1,
        };
        let keys: Vec<String> = action_buttons(&n).into_iter().map(|(k, _)| k).collect();
        assert_eq!(keys, ["reply", "a", "b"]);
    }
}
