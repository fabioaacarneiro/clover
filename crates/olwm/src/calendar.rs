//! O calendário do relógio (Windows 10): abre ao clicar no relógio do painel, logo
//! acima dele, encostado à direita. Setas mudam o mês; clicar fora fecha.

use std::time::Duration;

use chrono::{Datelike, Local};
use olwm_draw::calendar::{CalendarView, DayView, HEIGHT, WIDTH, arrow_rect, cell_rect, render_calendar};
use smithay::{
    backend::{
        allocator::Fourcc,
        renderer::{
            element::{
                Kind,
                memory::{MemoryRenderBuffer, MemoryRenderBufferRenderElement},
            },
            gles::GlesRenderer,
        },
    },
    reexports::calloop::{
        EventLoop,
        timer::{TimeoutAction, Timer},
    },
    utils::{Logical, Point, Rectangle, Transform},
};

use crate::backend::CalloopData;
use crate::calendar_grid::{month_grid, parse_week_start, shift_month, weekday_labels};
use crate::render::OlwmElement;
use crate::state::Olwm;

/// O calendário aberto.
pub struct Calendar {
    pub area: Rectangle<i32, Logical>,
    year: i32,
    month: u32,
    /// Mouse numa seta (`Some(true)` = mês seguinte) ou num dia.
    arrow_hover: Option<bool>,
    day_hover: Option<usize>,
    drawn: Option<(String, MemoryRenderBuffer, (i32, i32))>,
}

/// `[x, y, w, h]` contém o ponto (relativo ao calendário)?
fn inside(rect: [i32; 4], x: f64, y: f64) -> bool {
    let [rx, ry, rw, rh] = rect;
    x >= rx as f64 && x < (rx + rw) as f64 && y >= ry as f64 && y < (ry + rh) as f64
}

impl Olwm {
    pub fn toggle_calendar(&mut self) {
        if self.calendar.take().is_some() {
            self.dirty = true;
            return;
        }
        let work = self.work_area_at(self.pointer_location);
        let x = work.loc.x + work.size.w - WIDTH;
        let y = match self.config.panel.position {
            olwm_config::PanelPosition::Top => work.loc.y,
            _ => work.loc.y + work.size.h - HEIGHT,
        };
        let today = Local::now().date_naive();
        self.calendar = Some(Calendar {
            area: Rectangle::new((x, y).into(), (WIDTH, HEIGHT).into()),
            year: today.year(),
            month: today.month(),
            arrow_hover: None,
            day_hover: None,
            drawn: None,
        });
        self.dirty = true;
    }

    pub fn over_calendar(&self, p: Point<f64, Logical>) -> bool {
        self.calendar
            .as_ref()
            .is_some_and(|c| c.area.to_f64().contains(p))
    }

    pub fn calendar_motion(&mut self, p: Point<f64, Logical>) {
        let Some(cal) = self.calendar.as_mut() else { return };
        let (x, y) = (p.x - cal.area.loc.x as f64, p.y - cal.area.loc.y as f64);
        let arrow = [false, true].into_iter().find(|f| inside(arrow_rect(*f), x, y));
        let day = (0..42).find(|i| inside(cell_rect(*i), x, y));
        if arrow != cal.arrow_hover || day != cal.day_hover {
            cal.arrow_hover = arrow;
            cal.day_hover = day;
            self.dirty = true;
        }
    }

    /// Clique com o calendário aberto: setas mudam o mês; fora dele, fecha.
    pub fn calendar_click(&mut self, p: Point<f64, Logical>) {
        let Some(cal) = self.calendar.as_mut() else { return };
        if !cal.area.to_f64().contains(p) {
            self.calendar = None;
        } else if let Some(forward) = cal.arrow_hover {
            (cal.year, cal.month) = shift_month(cal.year, cal.month, forward);
        }
        self.dirty = true;
    }

    pub fn calendar_elements(&mut self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<OlwmElement>) {
        let week_start = parse_week_start(&self.config.panel.calendar_week_start);
        let Olwm {
            calendar,
            text,
            config,
            theme_generation,
            ..
        } = self;
        let Some(cal) = calendar.as_mut() else { return };
        let now = Local::now();
        let time = now.format("%H:%M:%S").to_string();
        let key = format!(
            "{scale}|{time}|{}-{}|{:?}|{:?}|{theme_generation}",
            cal.year, cal.month, cal.arrow_hover, cal.day_hover
        );
        let fresh = matches!(&cal.drawn, Some((k, _, _)) if *k == key);
        if !fresh {
            let today = now.date_naive();
            let days: Vec<DayView> = month_grid(cal.year, cal.month, week_start)
                .iter()
                .enumerate()
                .map(|(i, cell)| DayView {
                    label: cell.date.day().to_string(),
                    in_month: cell.in_month,
                    today: cell.date == today,
                    hover: cal.day_hover == Some(i),
                })
                .collect();
            let date = now.format("%A, %B %-d, %Y").to_string();
            let first = chrono::NaiveDate::from_ymd_opt(cal.year, cal.month, 1).unwrap_or_default();
            let month_title = first.format("%B %Y").to_string();
            let weekdays = weekday_labels(week_start);
            let view = CalendarView {
                time: &time,
                date: &date,
                month_title: &month_title,
                weekdays: &weekdays,
                days: &days,
                arrow_hover: cal.arrow_hover,
            };
            let pm = render_calendar(text, &config.theme, scale, &view);
            let size_px = (pm.width() as i32, pm.height() as i32);
            let buffer = MemoryRenderBuffer::from_slice(
                pm.data(),
                Fourcc::Abgr8888,
                size_px,
                1,
                Transform::Normal,
                None,
            );
            cal.drawn = Some((key, buffer, size_px));
        }
        let Some((_, buffer, size_px)) = &cal.drawn else {
            return;
        };
        let src = Rectangle::from_size((size_px.0 as f64, size_px.1 as f64).into());
        let loc = cal.area.loc.to_f64().to_physical(scale);
        let element = MemoryRenderBufferRenderElement::from_buffer(
            renderer,
            loc,
            buffer,
            None,
            Some(src),
            Some(cal.area.size),
            Kind::Unspecified,
        );
        match element {
            Ok(e) => out.push(e.into()),
            Err(e) => tracing::warn!("calendar upload failed: {e:?}"),
        }
    }
}

/// Com o calendário aberto, redesenha a cada segundo (a hora tem segundos).
pub fn start_ticker(event_loop: &mut EventLoop<CalloopData>) {
    let result =
        event_loop
            .handle()
            .insert_source(Timer::from_duration(Duration::from_secs(1)), |_, _, data| {
                if data.state.calendar.is_some() {
                    data.state.dirty = true;
                }
                TimeoutAction::ToDuration(Duration::from_secs(1))
            });
    if let Err(e) = result {
        tracing::warn!("calendar timer: {e}");
    }
}
