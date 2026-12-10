//! O painel (barra de tarefas do Windows 10), desenhado pelo próprio compositor
//! (decisão D13): botão Iniciar, um botão por janela (só o ícone), relógio e a
//! faixa de "mostrar a área de trabalho". Aparece em todos os monitores.
//!
//! As áreas esquerda, centro e direita vêm do `config.lua` (`panel.left` etc.).

use std::collections::HashMap;
use std::time::Duration;

use clover_apps::{entry_for_app_id, find_icon};
use clover_config::{Action, PanelPosition, WmMode};
use clover_draw::Pixmap;
use clover_draw::indicators::Indicator;
use clover_draw::panel::{ItemView, Placed, TASK_ICON, TRAY_ICON, render_panel};
use smithay::{
    backend::renderer::gles::GlesRenderer,
    desktop::Window,
    output::Output,
    utils::{Logical, Point, Rectangle},
};

use smithay::reexports::calloop::{
    EventLoop,
    timer::{TimeoutAction, Timer},
};

use crate::backend::CalloopData;
use crate::render::CloverElement;
use crate::state::Clover;
use crate::window_data::{app_id_of, title_of, with_data};

/// O que ocupa um pedaço do painel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    Start,
    /// O botão da janela número `n` da lista de tarefas.
    Task(usize),
    Clock,
    ShowDesktop,
    Network,
    Bluetooth,
    Volume,
    Battery,
    /// O ícone número `n` da bandeja (apps com StatusNotifierItem).
    Tray(usize),
    /// A seta "^" dos ícones escondidos da bandeja.
    TrayOverflow,
    /// O ícone da Central de Ações.
    Notifications,
}

/// Largura de cada item (pontos lógicos), como no Windows 10 com barra de 40 px.
fn item_width(name: &str) -> i32 {
    match name {
        "start" | "tasks" => 48,
        "clock" => 80,
        "show_desktop" => 5,
        "spacer" => 8,
        "network" | "bluetooth" | "volume" | "battery" => 32,
        "notifications" => 40,
        // Cada ícone da bandeja (e a seta dos escondidos).
        "tray" => 24,
        // Ainda não feitos (busca, avisos): não ocupam espaço.
        _ => 0,
    }
}

/// Os itens de uma área em ordem, com o espaço de cada um. `tasks` vira um botão por
/// janela e `tray` vira os itens dados em `tray` (a seta e os ícones fixados).
fn expand(names: &[String], task_count: usize, tray: &[Slot]) -> Vec<(Option<Slot>, i32)> {
    let mut out = Vec::new();
    for name in names {
        match name.as_str() {
            "tasks" => {
                for i in 0..task_count {
                    out.push((Some(Slot::Task(i)), item_width("tasks")));
                }
            }
            "tray" => {
                for slot in tray {
                    out.push((Some(*slot), item_width("tray")));
                }
            }
            "start" => out.push((Some(Slot::Start), item_width(name))),
            "clock" => out.push((Some(Slot::Clock), item_width(name))),
            "show_desktop" => out.push((Some(Slot::ShowDesktop), item_width(name))),
            "network" => out.push((Some(Slot::Network), item_width(name))),
            "bluetooth" => out.push((Some(Slot::Bluetooth), item_width(name))),
            "volume" => out.push((Some(Slot::Volume), item_width(name))),
            "battery" => out.push((Some(Slot::Battery), item_width(name))),
            "notifications" => out.push((Some(Slot::Notifications), item_width(name))),
            other => out.push((None, item_width(other))),
        }
    }
    out
}

/// Onde fica cada item num painel de largura `width`: a área esquerda a partir da
/// esquerda, a direita encostada na direita (o último item na ponta) e o centro no
/// meio. Devolve (item, x, largura). Puro, para testar.
pub fn layout(
    width: i32,
    left: &[String],
    center: &[String],
    right: &[String],
    task_count: usize,
    tray: &[Slot],
) -> Vec<(Slot, i32, i32)> {
    let mut out = Vec::new();
    let mut x = 0;
    for (slot, w) in expand(left, task_count, tray) {
        if let Some(slot) = slot {
            out.push((slot, x, w));
        }
        x += w;
    }
    let center_items = expand(center, task_count, tray);
    let center_width: i32 = center_items.iter().map(|(_, w)| w).sum();
    let mut x = (width - center_width) / 2;
    for (slot, w) in center_items {
        if let Some(slot) = slot {
            out.push((slot, x, w));
        }
        x += w;
    }
    let right_items = expand(right, task_count, tray);
    let right_width: i32 = right_items.iter().map(|(_, w)| w).sum();
    let mut x = width - right_width;
    for (slot, w) in right_items {
        if let Some(slot) = slot {
            out.push((slot, x, w));
        }
        x += w;
    }
    out
}

/// Painel já desenhado de um monitor.
pub struct PanelCache {
    key: String,
    /// O painel descrito (a placa de vídeo desenha; ver `list_render.rs`).
    list: clover_draw::draw_list::DrawList,
}

impl Clover {
    /// O retângulo do painel num monitor (`None` com o painel desligado).
    pub fn panel_rect(&self, output_area: Rectangle<i32, Logical>) -> Option<Rectangle<i32, Logical>> {
        let p = &self.config.panel;
        if !p.enabled {
            return None;
        }
        let h = p.height.min(output_area.size.h);
        let y = match p.position {
            PanelPosition::Top => output_area.loc.y,
            // Esquerda/direita (painel vertical) ainda não: fica embaixo.
            _ => output_area.loc.y + output_area.size.h - h,
        };
        Some(Rectangle::new(
            (output_area.loc.x, y).into(),
            (output_area.size.w, h).into(),
        ))
    }

    /// As janelas do painel: as do workspace ativo, na ordem em que abriram.
    pub fn task_windows(&self) -> Vec<Window> {
        let ws = self.active_workspace;
        self.windows
            .iter()
            .filter(|w| with_data(w, |d| d.workspace) == ws)
            .cloned()
            .collect()
    }

    /// Onde fica cada item do painel (sem os indicadores que este computador não tem).
    pub fn panel_layout(&self, width: i32) -> Vec<(Slot, i32, i32)> {
        let cfg = &self.config.panel;
        let available = |names: &Vec<String>| -> Vec<String> {
            names.iter().filter(|n| self.item_available(n)).cloned().collect()
        };
        layout(
            width,
            &available(&cfg.left),
            &available(&cfg.center),
            &available(&cfg.right),
            self.task_windows().len(),
            &self.tray_slots(),
        )
    }

    /// Um indicador só aparece se o sistema tem aquilo (Bluetooth, bateria...).
    fn item_available(&self, name: &str) -> bool {
        let slot = match name {
            "network" => Slot::Network,
            "bluetooth" => Slot::Bluetooth,
            "volume" => Slot::Volume,
            "battery" => Slot::Battery,
            _ => return true,
        };
        self.indicator(slot).is_some()
    }

    /// O ícone de um indicador pelo estado do sistema (`None` = não existe aqui).
    pub fn indicator(&self, slot: Slot) -> Option<Indicator> {
        use clover_system::network::Connection;
        let status = &self.system;
        match slot {
            Slot::Network if status.airplane => Some(Indicator::Airplane),
            Slot::Network => match status.network {
                Connection::Unknown => None,
                Connection::Disconnected => Some(Indicator::Offline),
                Connection::Ethernet => Some(Indicator::Ethernet),
                Connection::Wifi(signal) => Some(Indicator::Wifi {
                    bars: clover_draw::indicators::wifi_bars(signal),
                }),
            },
            Slot::Bluetooth => status.bluetooth.map(|on| Indicator::Bluetooth { on }),
            Slot::Volume => status.volume.map(|(v, muted)| Indicator::Volume {
                percent: (v * 100.0).round().min(100.0) as u8,
                muted,
            }),
            Slot::Battery => status.battery.map(|b| Indicator::Battery {
                percent: b.percent,
                plugged: b.plugged,
            }),
            _ => None,
        }
    }

    /// O painel some no monitor em que a janela em foco está em tela cheia.
    fn panel_visible(&self, output_area: Rectangle<i32, Logical>) -> bool {
        let Some(w) = self.focused_window() else {
            return true;
        };
        if !crate::window_data::is_fullscreen(&w) {
            return true;
        }
        let loc = self.space.element_location(&w);
        !loc.is_some_and(|l| output_area.contains(l))
    }

    /// O retângulo do painel neste monitor, se ele estiver aparecendo agora.
    fn visible_panel_rect(&self, output_area: Rectangle<i32, Logical>) -> Option<Rectangle<i32, Logical>> {
        self.panel_rect(output_area)
            .filter(|_| self.panel_visible(output_area))
    }

    /// O item do painel sob o mouse.
    pub fn panel_at(&self, p: Point<f64, Logical>) -> Option<Slot> {
        for output in self.space.outputs() {
            let Some(area) = self.space.output_geometry(output) else {
                continue;
            };
            let Some(rect) = self.visible_panel_rect(area) else {
                continue;
            };
            if !rect.to_f64().contains(p) {
                continue;
            }
            let x = (p.x - rect.loc.x as f64) as i32;
            let items = self.panel_layout(rect.size.w);
            let hit = items.into_iter().find(|(_, ix, iw)| x >= *ix && x < ix + iw);
            return hit.map(|(slot, _, _)| slot);
        }
        None
    }

    /// O mouse está em cima do painel (o painel fica na frente das janelas).
    pub fn over_panel(&self, p: Point<f64, Logical>) -> bool {
        self.space.outputs().any(|o| {
            let area = self.space.output_geometry(o);
            area.and_then(|a| self.visible_panel_rect(a))
                .is_some_and(|r| r.to_f64().contains(p))
        })
    }

    /// Clique num item do painel.
    pub fn panel_clicked(&mut self, slot: Slot) {
        match slot {
            Slot::Start => self.toggle_start_menu(),
            Slot::ShowDesktop => self.run(Action::ShowDesktop),
            Slot::Clock => self.toggle_calendar(),
            Slot::Network => self.open_network_flyout(),
            // Como no Windows 10: o Bluetooth abre o menu também no clique esquerdo.
            Slot::Bluetooth => self.open_system_menu(Slot::Bluetooth),
            Slot::Volume => self.toggle_volume_flyout(),
            Slot::Battery => self.open_battery_flyout(),
            Slot::Tray(i) => self.tray_clicked(i, crate::input::BTN_LEFT),
            Slot::TrayOverflow => self.open_tray_overflow(),
            Slot::Notifications => self.open_action_center(),
            Slot::Task(i) => {
                if let Some(w) = self.task_windows().get(i).cloned() {
                    self.task_clicked(&w);
                }
            }
        }
        self.dirty = true;
    }

    /// Botão de uma janela no painel: minimizada → volta; em foco → minimiza (só no
    /// float, como no Windows); senão → foco.
    fn task_clicked(&mut self, w: &Window) {
        if self.minimized.contains(w) {
            self.unminimize(w);
        } else if self.mode == WmMode::Float && self.focused_window().as_ref() == Some(w) {
            self.minimize(w);
        } else {
            self.focus_window(Some(w));
        }
    }

    /// `show_desktop` (`Super+D` e a faixa do canto): minimiza tudo; de novo, volta
    /// o que foi minimizado assim.
    pub fn toggle_show_desktop(&mut self) {
        if self.mode != WmMode::Float {
            return;
        }
        let visible: Vec<Window> = self.space.elements().cloned().collect();
        if visible.is_empty() {
            for w in std::mem::take(&mut self.desktop_hidden) {
                self.unminimize(&w);
            }
            return;
        }
        for w in &visible {
            self.minimize(w);
        }
        self.desktop_hidden = visible;
    }

    /// O ícone de uma janela (pelo `app_id` → arquivo `.desktop` → nome do ícone).
    pub fn task_icon(&mut self, app_id: &str, size: u32) -> Option<Pixmap> {
        let icon_name = match entry_for_app_id(&self.desktop_entries, app_id) {
            Some(entry) if !entry.icon.is_empty() => entry.icon.clone(),
            _ => app_id.to_string(),
        };
        self.icon_by_name(&icon_name, size)
    }

    /// Um ícone do tema pelo nome, no tamanho `size` (pixels), com cache.
    pub fn icon_by_name(&mut self, name: &str, size: u32) -> Option<Pixmap> {
        let key = (name.to_string(), size);
        if let Some(icon) = self.icon_cache.get(&key) {
            return icon.clone();
        }
        let dirs = clover_apps::data_dirs();
        let icon = find_icon(name, size, &self.config.theme.icon_theme, &dirs)
            .and_then(|path| clover_draw::image::load_icon(&path, size));
        self.icon_cache.insert(key, icon.clone());
        icon
    }

    /// Os elementos do painel de todos os monitores.
    pub fn panel_elements(&mut self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<CloverElement>) {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        for output in outputs {
            let Some(area) = self.space.output_geometry(&output) else {
                continue;
            };
            let Some(rect) = self.visible_panel_rect(area) else {
                continue;
            };
            if let Some(elements) = self.one_panel(renderer, &output.name(), rect, scale) {
                out.extend(elements);
            }
        }
    }

    fn one_panel(
        &mut self,
        renderer: &mut GlesRenderer,
        name: &str,
        rect: Rectangle<i32, Logical>,
        scale: f64,
    ) -> Option<Vec<CloverElement>> {
        let cfg = self.config.panel.clone();
        let tasks = self.task_windows();
        let focused = self.focused_window();
        let hover = self
            .over_panel(self.pointer_location)
            .then(|| self.panel_at(self.pointer_location))
            .flatten();
        let now = chrono::Local::now();
        let time = now.format(&cfg.clock_format).to_string();
        let date = now.format(&cfg.date_format).to_string();
        let items = self.panel_layout(rect.size.w);

        // Tudo o que muda a imagem, num texto (refaz só quando muda).
        let mut key = format!(
            "{}x{}@{scale}|{}|{time}|{date}|{hover:?}|{:?}|tray {}|unread {}",
            rect.size.w,
            rect.size.h,
            self.theme_generation,
            self.system,
            self.tray.generation,
            self.notifications.unread
        );
        for w in &tasks {
            key.push_str(&format!(
                "|{}{}{}{}",
                app_id_of(w),
                focused.as_ref() == Some(w),
                with_data(w, |d| d.attention),
                title_of(w)
            ));
        }
        let fresh = self.panel_cache.get(name).is_some_and(|c| c.key == key);
        if !fresh {
            let icon_px = (TASK_ICON as f64 * scale).round() as u32;
            let icons: Vec<Option<Pixmap>> = tasks
                .iter()
                .map(|w| self.task_icon(&app_id_of(w), icon_px))
                .collect();
            let titles: Vec<String> = tasks.iter().map(title_of).collect();
            let tray_px = (TRAY_ICON as f64 * scale).round() as u32;
            let tray_items = self.tray.items.clone();
            let tray_icons: Vec<Option<Pixmap>> = tray_items
                .iter()
                .map(|item| self.tray_icon(item, tray_px))
                .collect();
            let mut placed = Vec::new();
            for (slot, x, w) in &items {
                let is_hover = hover == Some(*slot);
                let view = match slot {
                    Slot::Start => ItemView::Start { hover: is_hover },
                    Slot::Clock => ItemView::Clock {
                        time: &time,
                        date: &date,
                        hover: is_hover,
                    },
                    Slot::ShowDesktop => ItemView::ShowDesktop { hover: is_hover },
                    Slot::TrayOverflow => ItemView::Indicator {
                        indicator: Indicator::TrayArrow,
                        hover: is_hover,
                    },
                    Slot::Notifications => ItemView::Indicator {
                        indicator: Indicator::Notifications {
                            unread: self.notifications.unread,
                        },
                        hover: is_hover,
                    },
                    Slot::Network | Slot::Bluetooth | Slot::Volume | Slot::Battery => {
                        // `panel_layout` só põe indicadores que existem.
                        let Some(indicator) = self.indicator(*slot) else {
                            continue;
                        };
                        ItemView::Indicator {
                            indicator,
                            hover: is_hover,
                        }
                    }
                    Slot::Tray(i) => ItemView::TrayIcon {
                        icon: tray_icons[*i].as_ref(),
                        title: &tray_items[*i].title,
                        hover: is_hover,
                    },
                    Slot::Task(i) => ItemView::Task {
                        icon: icons[*i].as_ref(),
                        title: &titles[*i],
                        active: focused.as_ref() == Some(&tasks[*i]),
                        hover: is_hover,
                        attention: with_data(&tasks[*i], |d| d.attention),
                    },
                };
                placed.push(Placed { x: *x, w: *w, view });
            }
            let pm = render_panel(
                &mut self.text,
                &self.config.theme,
                rect.size.w,
                rect.size.h,
                scale,
                &placed,
            );
            self.panel_cache
                .insert(name.to_string(), PanelCache { key, list: pm });
        }
        let list = self.panel_cache.get(name)?.list.clone();
        let mut elements = Vec::new();
        self.piece_elements(
            renderer,
            &format!("panel {name}"),
            &list,
            rect.loc,
            scale,
            &mut elements,
        );
        Some(elements)
    }
}

/// Segundos até a próxima virada de minuto (o relógio só precisa mudar aí).
fn seconds_to_next_minute() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    60 - now.as_secs() % 60
}

/// Redesenha o painel a cada minuto (o relógio). Fora disso o painel não gasta nada.
pub fn start_clock(event_loop: &mut EventLoop<CalloopData>) {
    let first = Duration::from_secs(seconds_to_next_minute());
    let result = event_loop
        .handle()
        .insert_source(Timer::from_duration(first), |_, _, data| {
            data.state.dirty = true;
            TimeoutAction::ToDuration(Duration::from_secs(seconds_to_next_minute()))
        });
    if let Err(e) = result {
        tracing::warn!("clock timer: {e}");
    }
}

/// Cache dos ícones: (nome do ícone, tamanho em pixels) → ícone (ou nenhum).
pub type IconCache = HashMap<(String, u32), Option<Pixmap>>;

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn default_layout() {
        let left = names(&["start", "search", "tasks"]);
        let right = names(&["tray", "network", "clock", "show_desktop"]);
        let items = layout(1280, &left, &[], &right, 2, &[]);
        assert_eq!(
            items,
            vec![
                (Slot::Start, 0, 48),
                (Slot::Task(0), 48, 48),
                (Slot::Task(1), 96, 48),
                (Slot::Network, 1163, 32),
                (Slot::Clock, 1195, 80),
                (Slot::ShowDesktop, 1275, 5),
            ]
        );
    }

    #[test]
    fn centered_tasks() {
        // Tarefas no meio (como o Windows 11, se alguém quiser).
        let items = layout(1000, &names(&["start"]), &names(&["tasks"]), &[], 2, &[]);
        assert_eq!(items[1], (Slot::Task(0), 452, 48));
        assert_eq!(items[2], (Slot::Task(1), 500, 48));
    }

    #[test]
    fn tray_icons_before_the_indicators() {
        let right = names(&["tray", "network", "clock", "show_desktop"]);
        let tray = [Slot::TrayOverflow, Slot::Tray(2)];
        let items = layout(1280, &[], &[], &right, 0, &tray);
        // A seta e um ícone fixado, de 24 cada, antes da rede (que fica em 1163, como
        // sem bandeja).
        assert_eq!(items[0], (Slot::TrayOverflow, 1115, 24));
        assert_eq!(items[1], (Slot::Tray(2), 1139, 24));
        assert_eq!(items[2], (Slot::Network, 1163, 32));
    }
}
