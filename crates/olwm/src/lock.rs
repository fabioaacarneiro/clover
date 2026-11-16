//! Bloqueio de tela (Windows 10): o compositor esconde todas as janelas e desenha só
//! o papel de parede, o relógio e o campo da senha. Nenhum app recebe teclado nem
//! mouse até a senha certa (conferida pelo PAM, em segundo plano).
//!
//! Bloqueia com `lock` (`Super+L` no modo float), pelo menu Iniciar (energia → Lock)
//! e antes de suspender (Sleep).

use std::collections::HashMap;

use chrono::Local;
use olwm_draw::lock::{LockView, render_lock};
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
    desktop::Window,
    input::keyboard::Keysym,
    output::Output,
    reexports::calloop::{EventLoop, channel},
    utils::{Rectangle, Transform},
};

use crate::backend::CalloopData;
use crate::render::OlwmElement;
use crate::state::Olwm;

#[derive(Default)]
pub struct LockScreen {
    password: String,
    message: Option<String>,
    /// Conferindo a senha (o PAM pode levar uns segundos).
    checking: bool,
    /// A janela que tinha o foco (volta a ter ao desbloquear).
    focused_before: Option<Window>,
    /// Desenho por monitor.
    drawn: HashMap<String, (String, MemoryRenderBuffer, (i32, i32))>,
}

/// Liga o canal por onde chega a resposta do PAM.
pub fn init(event_loop: &mut EventLoop<CalloopData>, state: &mut Olwm) {
    let (sender, receiver) = channel::channel::<bool>();
    state.lock_results = Some(sender);
    let result = event_loop.handle().insert_source(receiver, |event, _, data| {
        if let channel::Event::Msg(ok) = event {
            data.state.password_checked(ok);
        }
    });
    if let Err(e) = result {
        tracing::warn!("lock screen: {e}");
    }
}

impl Olwm {
    pub fn is_locked(&self) -> bool {
        self.lock.is_some()
    }

    /// Bloqueia a tela.
    pub fn lock_screen(&mut self) {
        if self.greeter || self.is_locked() {
            return;
        }
        self.close_start_menu();
        self.calendar = None;
        self.volume_flyout = None;
        self.switcher = None;
        let focused_before = self.focused_window();
        // Nenhum app com o teclado enquanto bloqueado.
        self.focus_window(None);
        self.lock = Some(LockScreen {
            focused_before,
            ..LockScreen::default()
        });
        tracing::info!("screen locked");
        self.dirty = true;
    }

    /// Uma tecla na tela bloqueada.
    pub fn lock_key(&mut self, sym: Keysym, character: Option<char>) {
        let Some(lock) = self.lock.as_mut() else { return };
        if lock.checking {
            return;
        }
        match sym {
            Keysym::Return | Keysym::KP_Enter => self.submit_password(),
            Keysym::BackSpace => {
                lock.password.pop();
            }
            Keysym::Escape => lock.password.clear(),
            _ => {
                if let Some(c) = character.filter(|c| !c.is_control()) {
                    lock.password.push(c);
                    lock.message = None;
                }
            }
        }
        self.dirty = true;
    }

    /// Manda a senha para o PAM (numa linha de execução à parte).
    fn submit_password(&mut self) {
        let Some(lock) = self.lock.as_mut() else { return };
        if lock.password.is_empty() {
            return;
        }
        let password = std::mem::take(&mut lock.password);
        lock.checking = true;
        let user = std::env::var("USER").unwrap_or_default();
        let Some(sender) = self.lock_results.clone() else {
            return;
        };
        std::thread::spawn(move || {
            let ok = olwm_system::pam::check_password(&user, &password).is_ok();
            let _ = sender.send(ok);
        });
    }

    /// A resposta do PAM chegou.
    pub fn password_checked(&mut self, ok: bool) {
        if ok {
            let focused_before = self.lock.take().and_then(|l| l.focused_before);
            tracing::info!("screen unlocked");
            match focused_before {
                Some(w) if self.space.element_location(&w).is_some() => self.focus_window(Some(&w)),
                _ => self.focus_topmost(),
            }
        } else if let Some(lock) = self.lock.as_mut() {
            lock.checking = false;
            lock.message = Some("The password is incorrect. Try again.".into());
        }
        self.dirty = true;
    }

    /// A tela de bloqueio em cada monitor.
    pub fn lock_elements(&mut self, renderer: &mut GlesRenderer, scale: f64, out: &mut Vec<OlwmElement>) {
        let outputs: Vec<Output> = self.space.outputs().cloned().collect();
        let now = Local::now();
        let time = now.format(&self.config.panel.clock_format).to_string();
        let date = now.format("%A, %B %-d").to_string();
        let name = std::env::var("USER").unwrap_or_default();
        let Olwm {
            lock,
            text,
            config,
            theme_generation,
            space,
            ..
        } = self;
        let Some(lock) = lock.as_mut() else { return };
        for output in outputs {
            let Some(geometry) = space.output_geometry(&output) else {
                continue;
            };
            let key = format!(
                "{scale}|{time}|{date}|{}|{:?}|{}|{geometry:?}|{theme_generation}",
                lock.password.len(),
                lock.message,
                lock.checking
            );
            let output_name = output.name();
            let fresh = lock.drawn.get(&output_name).is_some_and(|(k, _, _)| *k == key);
            if !fresh {
                let view = LockView {
                    time: &time,
                    date: &date,
                    name: &name,
                    password_len: lock.password.chars().count(),
                    message: lock.message.as_deref(),
                    checking: lock.checking,
                };
                let pm = render_lock(
                    text,
                    &config.theme,
                    (geometry.size.w, geometry.size.h),
                    scale,
                    &view,
                );
                let size_px = (pm.width() as i32, pm.height() as i32);
                let buffer = MemoryRenderBuffer::from_slice(
                    pm.data(),
                    Fourcc::Abgr8888,
                    size_px,
                    1,
                    Transform::Normal,
                    None,
                );
                lock.drawn.insert(output_name.clone(), (key, buffer, size_px));
            }
            let Some((_, buffer, size_px)) = lock.drawn.get(&output_name) else {
                continue;
            };
            let src = Rectangle::from_size((size_px.0 as f64, size_px.1 as f64).into());
            let element = MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                geometry.loc.to_f64().to_physical(scale),
                buffer,
                None,
                Some(src),
                Some(geometry.size),
                Kind::Unspecified,
            );
            match element {
                Ok(e) => out.push(e.into()),
                Err(e) => tracing::warn!("lock screen upload failed: {e:?}"),
            }
        }
    }
}
