//! Inatividade: depois de um tempo sem teclado nem mouse, o clover apaga os monitores
//! e, depois de outro tempo, bloqueia a tela e suspende o computador (System > Power &
//! sleep; `power.*` no `config.lua`). Qualquer tecla ou movimento acorda a tela.
//!
//! Dois relógios:
//! - `last_input`: o último uso do teclado/mouse (o aviso "input idle" dos apps);
//! - `idle_since`: o mesmo, mas também recomeça quando um app deixa de pedir a tela
//!   acesa (os prazos de apagar e suspender "contam a partir dali").
//!
//! Um timer do calloop confere tudo pelo menos uma vez por segundo, e mais cedo quando
//! um aviso de app (`ext-idle-notify`, ver `handlers/idle.rs`) vence antes disso. A
//! decisão em si é uma função pura ([`idle_decision`]), testada sem Smithay.

use std::time::{Duration, Instant};

use clover_config::IdleTimes;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};

use crate::state::Clover;

/// O maior intervalo entre duas conferências.
const TICK: Duration = Duration::from_secs(1);

/// O que fazer agora.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IdleStep {
    Nothing,
    ScreenOff,
    Suspend,
}

/// O estado da inatividade.
pub struct IdleState {
    pub last_input: Instant,
    pub idle_since: Instant,
    /// Os monitores estão apagados.
    pub screen_off: bool,
    /// Algum app visível pedia a tela acesa na última conferência.
    pub inhibited: bool,
    /// Tempo parado fingido pelo comando de teste `idle-for` (somado ao de verdade).
    pub debug_offset: Duration,
}

impl IdleState {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            last_input: now,
            idle_since: now,
            screen_off: false,
            inhibited: false,
            debug_offset: Duration::ZERO,
        }
    }
}

/// Decide o que fazer com `idle_seconds` parado e os prazos (minutos; 0 = "Never").
/// - Um app pedindo a tela acesa: nada.
/// - Suspender vem antes de apagar (se o prazo de suspender for menor, não espera o
///   de apagar). Na tela de login não se suspende.
/// - Apagar só uma vez (`screen_off` já apagada: nada).
pub fn idle_decision(
    idle_seconds: u64,
    times: IdleTimes,
    inhibited: bool,
    greeter: bool,
    screen_off: bool,
) -> IdleStep {
    if inhibited {
        return IdleStep::Nothing;
    }
    let reached = |minutes: u32| minutes > 0 && idle_seconds >= minutes as u64 * 60;
    if !greeter && reached(times.sleep) {
        return IdleStep::Suspend;
    }
    if !screen_off && reached(times.screen_off) {
        return IdleStep::ScreenOff;
    }
    IdleStep::Nothing
}

/// Quanto esperar até a próxima conferência: o próximo prazo de um aviso dos apps (se
/// vier antes), senão o intervalo normal.
pub fn next_check(now: Instant, deadlines: &[Instant]) -> Duration {
    let mut wait = TICK;
    for deadline in deadlines {
        let remaining = deadline.saturating_duration_since(now);
        if remaining < wait {
            wait = remaining;
        }
    }
    // Nunca zero: um prazo que acabou de vencer é tratado na próxima volta.
    wait.max(Duration::from_millis(10))
}

impl Clover {
    /// Liga o relógio da inatividade (uma vez, ao iniciar).
    pub fn start_idle_timer(&mut self) {
        let inserted = self
            .loop_handle
            .insert_source(Timer::from_duration(TICK), |_, _, data| {
                let wait = data.state.idle_tick();
                TimeoutAction::ToDuration(wait)
            });
        if let Err(e) = inserted {
            tracing::warn!("idle timer: {e}");
        }
    }

    /// Uso do teclado ou do mouse: zera os relógios e avisa os apps ("resumed").
    pub fn idle_activity(&mut self) {
        let now = Instant::now();
        self.idle.last_input = now;
        self.idle.idle_since = now;
        self.idle.debug_offset = Duration::ZERO;
        self.idle_notify_resumed();
    }

    /// Há algum app visível pedindo a tela acesa?
    fn idle_inhibited(&self) -> bool {
        self.idle_inhibitors
            .iter()
            .any(|surface| self.surface_is_visible(surface))
    }

    /// Os prazos que valem agora (tomada ou bateria; a tela de login usa os da tomada).
    fn idle_times(&self) -> IdleTimes {
        let on_battery = !self.greeter && self.system.battery.is_some_and(|b| !b.plugged);
        self.config.power.times(on_battery)
    }

    /// Confere a inatividade; devolve quanto esperar até a próxima conferência.
    pub fn idle_tick(&mut self) -> Duration {
        let now = Instant::now();
        let inhibited = self.idle_inhibited();
        // Um app parou de pedir a tela acesa: os prazos recomeçam daqui.
        if self.idle.inhibited && !inhibited {
            self.idle.idle_since = now;
            self.idle.debug_offset = Duration::ZERO;
        }
        self.idle.inhibited = inhibited;
        let offset = self.idle.debug_offset;
        let idle_seconds = (now.duration_since(self.idle.idle_since) + offset).as_secs();
        let step = idle_decision(
            idle_seconds,
            self.idle_times(),
            inhibited,
            self.greeter,
            self.idle.screen_off,
        );
        match step {
            IdleStep::Nothing => {}
            IdleStep::ScreenOff => self.set_screen_off(true),
            IdleStep::Suspend => self.suspend_now(),
        }
        let deadlines = self.idle_notify_tick(now, offset);
        next_check(now, &deadlines)
    }

    /// Apaga ou acende todos os monitores.
    pub fn set_screen_off(&mut self, off: bool) {
        if self.idle.screen_off == off {
            return;
        }
        tracing::info!("screens {}", if off { "off" } else { "on" });
        self.idle.screen_off = off;
        self.dirty = true;
    }

    /// Bloqueia a tela e suspende (como o Sleep do menu Iniciar).
    pub fn suspend_now(&mut self) {
        tracing::info!("idle: suspending");
        // Ao acordar, a tela de bloqueio tem que aparecer acesa.
        self.set_screen_off(false);
        self.lock_screen();
        std::thread::spawn(clover_system::power::suspend);
        // A contagem recomeça (ao voltar da suspensão, ou no modo de teste, em que a
        // máquina não suspende de verdade).
        let now = Instant::now();
        self.idle.idle_since = now;
        self.idle.last_input = now;
        self.idle.debug_offset = Duration::ZERO;
    }

    /// Comando de teste `idle-for 600`: finge 600 s parado e confere na hora.
    pub fn debug_idle_for(&mut self, seconds: u64) {
        self.idle.debug_offset += Duration::from_secs(seconds);
        self.idle_tick();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn times(screen_off: u32, sleep: u32) -> IdleTimes {
        IdleTimes { screen_off, sleep }
    }

    #[test]
    fn screen_then_sleep() {
        let t = times(10, 30);
        assert_eq!(idle_decision(599, t, false, false, false), IdleStep::Nothing);
        assert_eq!(idle_decision(600, t, false, false, false), IdleStep::ScreenOff);
        // Já apagada: nada até a hora de suspender.
        assert_eq!(idle_decision(900, t, false, false, true), IdleStep::Nothing);
        assert_eq!(idle_decision(1800, t, false, false, true), IdleStep::Suspend);
    }

    #[test]
    fn never_means_zero() {
        assert_eq!(
            idle_decision(100_000, times(0, 0), false, false, false),
            IdleStep::Nothing
        );
        assert_eq!(
            idle_decision(600, times(10, 0), false, false, false),
            IdleStep::ScreenOff
        );
        assert_eq!(
            idle_decision(1800, times(0, 30), false, false, false),
            IdleStep::Suspend
        );
    }

    #[test]
    fn sleep_before_screen_off() {
        // Suspender aos 5 min sem esperar o apagar dos 10.
        assert_eq!(
            idle_decision(300, times(10, 5), false, false, false),
            IdleStep::Suspend
        );
    }

    #[test]
    fn inhibited_and_greeter() {
        assert_eq!(
            idle_decision(100_000, times(10, 30), true, false, false),
            IdleStep::Nothing
        );
        // Tela de login: apaga, mas não suspende.
        assert_eq!(
            idle_decision(1800, times(10, 30), false, true, false),
            IdleStep::ScreenOff
        );
        assert_eq!(
            idle_decision(1800, times(10, 30), false, true, true),
            IdleStep::Nothing
        );
    }

    #[test]
    fn next_check_waits_for_the_nearest() {
        let now = Instant::now();
        assert_eq!(next_check(now, &[]), TICK);
        let soon = now + Duration::from_millis(300);
        assert_eq!(
            next_check(now, &[now + TICK * 5, soon]),
            Duration::from_millis(300)
        );
        // Vencido: espera um instante mínimo, nunca zero.
        assert_eq!(next_check(now, &[now]), Duration::from_millis(10));
    }
}
