//! As teclas de som, mídia e brilho do teclado (`XF86AudioRaiseVolume`,
//! `XF86MonBrightnessUp`...): o que cada ação faz e a repetição ao segurar.
//!
//! Por que o próprio clover repete a tecla: o libinput manda só o "apertou" e o
//! "soltou"; quem repete uma tecla segurada é o app que recebe a tecla (pelo
//! `repeat_delay`/`repeat_rate` que o compositor informa). Estas teclas o clover toma
//! para si, então ele mesmo repete, com um timer do calloop.
//!
//! As mudanças são "otimistas": o valor novo vai para o estado do painel na hora (e
//! para o aviso na tela, `osd.rs`), e o `wpctl`/`brightnessctl` grava em segundo plano.

use std::time::Duration;

use clover_config::{Action, MediaArg, StepArg, VolumeArg};
use clover_draw::osd::OsdKind;
use clover_system::media::MediaCommand;
use smithay::reexports::calloop::{
    RegistrationToken,
    timer::{TimeoutAction, Timer},
};

use crate::state::Clover;

/// Quanto uma tecla de volume muda (2%, como no Windows 10).
pub const VOLUME_KEY_STEP: i32 = 2;
/// Quanto uma tecla de brilho muda.
pub const BRIGHTNESS_KEY_STEP: i32 = 10;

/// Uma tecla segurada que repete a ação.
pub struct KeyRepeat {
    /// O código da tecla (a soltura dela para a repetição).
    pub code: u32,
    /// O timer no laço de eventos (tirado ao parar).
    token: RegistrationToken,
}

/// O volume depois de uma tecla, em porcentagem inteira (0–100). Contar em
/// porcentagem inteira evita que 0,5 + 0,02 + 0,02... acumule erro de arredondamento.
pub fn volume_key_step(current: f32, up: bool) -> u8 {
    let percent = (current * 100.0).round() as i32;
    let delta = if up { VOLUME_KEY_STEP } else { -VOLUME_KEY_STEP };
    (percent + delta).clamp(0, 100) as u8
}

/// O comando do `playerctl` para cada tecla de mídia.
fn media_command(arg: MediaArg) -> MediaCommand {
    match arg {
        MediaArg::PlayPause => MediaCommand::PlayPause,
        MediaArg::Pause => MediaCommand::Pause,
        MediaArg::Next => MediaCommand::Next,
        MediaArg::Prev => MediaCommand::Previous,
        MediaArg::Stop => MediaCommand::Stop,
    }
}

/// O tempo até a próxima repetição para `repeat_rate` teclas por segundo.
pub fn repeat_interval(rate: i32) -> Option<Duration> {
    if rate <= 0 {
        return None;
    }
    Some(Duration::from_millis((1000 / rate).max(1) as u64))
}

impl Clover {
    /// As teclas de volume: subir, descer e mudo. Sem PipeWire, nada.
    pub fn volume_key(&mut self, arg: VolumeArg) {
        let Some((value, muted)) = self.system.volume else {
            return;
        };
        match arg {
            VolumeArg::Mute => {
                self.toggle_mute();
                self.show_osd(OsdKind::Volume { muted: !muted }, percent_of(value));
            }
            VolumeArg::Up | VolumeArg::Down => {
                let up = arg == VolumeArg::Up;
                let percent = volume_key_step(value, up);
                // Subir o volume tira o mudo (como no Windows 10).
                let unmute = up && muted;
                if unmute {
                    std::thread::spawn(|| clover_system::audio::set_mute(false));
                }
                let now_muted = muted && !unmute;
                self.system.volume = Some((percent as f32 / 100.0, now_muted));
                clover_system::audio::set_volume_in_background(percent as f32 / 100.0);
                self.show_osd(OsdKind::Volume { muted: now_muted }, percent);
            }
        }
        self.dirty = true;
    }

    /// As teclas de brilho. Sem luz de fundo controlável, nada.
    pub fn brightness_key(&mut self, arg: StepArg) {
        let Some(current) = self.system.brightness else {
            return;
        };
        let delta = match arg {
            StepArg::Up => BRIGHTNESS_KEY_STEP,
            StepArg::Down => -BRIGHTNESS_KEY_STEP,
        };
        let percent = clover_system::brightness::step(current, delta);
        self.system.brightness = Some(percent);
        clover_system::brightness::set_brightness_in_background(percent);
        self.show_osd(OsdKind::Brightness, percent);
        self.dirty = true;
    }

    /// As teclas de mídia, mandadas ao player ativo (em segundo plano: o `playerctl`
    /// pode levar um instante procurando o player).
    pub fn media_key(&mut self, arg: MediaArg) {
        let command = media_command(arg);
        std::thread::spawn(move || clover_system::media::command(command));
    }

    /// O mudo do microfone.
    pub fn mic_mute_key(&mut self) {
        std::thread::spawn(clover_system::audio::toggle_mic_mute);
    }

    /// Começa a repetir a ação da tecla `code` (se for das que repetem): a primeira
    /// repetição depois do `repeat_delay`, as outras no ritmo do `repeat_rate`.
    pub fn start_key_repeat(&mut self, code: u32, action: &Action) {
        self.stop_key_repeat();
        if !action.repeats() {
            return;
        }
        let keyboard = &self.config.input.keyboard;
        let Some(interval) = repeat_interval(keyboard.repeat_rate) else {
            return;
        };
        let delay = Duration::from_millis(keyboard.repeat_delay.max(0) as u64);
        let action = action.clone();
        let timer = Timer::from_duration(delay);
        let inserted = self.loop_handle.insert_source(timer, move |_, _, data| {
            let still_held = data.state.key_repeat.as_ref().is_some_and(|r| r.code == code);
            if !still_held {
                return TimeoutAction::Drop;
            }
            data.state.run(action.clone());
            TimeoutAction::ToDuration(interval)
        });
        match inserted {
            Ok(token) => self.key_repeat = Some(KeyRepeat { code, token }),
            Err(e) => tracing::warn!("key repeat: {e}"),
        }
    }

    /// Para a repetição (a tecla foi solta, a tela foi bloqueada...).
    pub fn stop_key_repeat(&mut self) {
        if let Some(repeat) = self.key_repeat.take() {
            self.loop_handle.remove(repeat.token);
        }
    }
}

/// O volume (0.0–1.0) em porcentagem inteira.
fn percent_of(value: f32) -> u8 {
    (value * 100.0).round().clamp(0.0, 100.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn volume_steps() {
        assert_eq!(volume_key_step(0.5, true), 52);
        assert_eq!(volume_key_step(0.5, false), 48);
        assert_eq!(volume_key_step(0.99, true), 100);
        assert_eq!(volume_key_step(0.01, false), 0);
        assert_eq!(volume_key_step(0.0, false), 0);
        // Volume acima de 100% (o `wpctl` aceita): a tecla traz para 100.
        assert_eq!(volume_key_step(1.3, true), 100);
    }

    #[test]
    fn repeat_intervals() {
        assert_eq!(repeat_interval(25), Some(Duration::from_millis(40)));
        assert_eq!(repeat_interval(0), None);
        assert_eq!(repeat_interval(5000), Some(Duration::from_millis(1)));
    }

    #[test]
    fn percent_rounding() {
        assert_eq!(percent_of(0.524), 52);
        assert_eq!(percent_of(1.5), 100);
    }
}
