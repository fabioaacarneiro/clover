//! A área de trabalho com ícones (decisão D27): um `clover-desktop` por monitor, na
//! camada de fundo (atrás das janelas, em cima do papel de parede).
//!
//! Uma vez por segundo o clover compara os monitores com os processos que estão
//! rodando: inicia o que falta (`clover-desktop --output <nome>`, com `--primary` no
//! primeiro monitor), para o de um monitor que saiu e reinicia o que caiu — no máximo
//! uma vez a cada 5 s por monitor, para um app quebrado não virar um laço.
//!
//! Desligado com `desktop.icons = false` (e nos testes de tela, com
//! `CLOVER_DESKTOP=0`, a não ser no cenário da área de trabalho).

use std::collections::HashMap;
use std::time::{Duration, Instant};

use smithay::reexports::calloop::{
    EventLoop,
    timer::{TimeoutAction, Timer},
};

use crate::backend::CalloopData;
use crate::state::Clover;

/// O menor intervalo entre dois inícios do app no mesmo monitor.
const RESTART_EVERY: Duration = Duration::from_secs(5);

/// Os processos da área de trabalho, por monitor.
#[derive(Default)]
pub struct DesktopApps {
    /// Monitor → número do processo rodando.
    running: HashMap<String, u32>,
    /// Monitor → quando o app foi iniciado da última vez.
    last_start: HashMap<String, Instant>,
}

/// O que fazer agora: quais monitores ganham um app (e se é o principal) e quais
/// perdem o seu.
#[derive(Debug, Default, PartialEq)]
pub struct Plan {
    pub start: Vec<(String, bool)>,
    pub stop: Vec<String>,
}

/// Compara os monitores (na ordem; o primeiro é o principal) com os que têm app.
/// `enabled = false`: para todos.
pub fn plan(outputs: &[String], running: &[String], enabled: bool) -> Plan {
    let mut out = Plan::default();
    for name in running {
        if !enabled || !outputs.contains(name) {
            out.stop.push(name.clone());
        }
    }
    if enabled {
        for (index, name) in outputs.iter().enumerate() {
            if !running.contains(name) {
                out.start.push((name.clone(), index == 0));
            }
        }
    }
    out
}

/// Pode iniciar de novo: nunca iniciou, ou já passaram 5 s.
pub fn may_start(last_start: Option<Instant>, now: Instant) -> bool {
    match last_start {
        None => true,
        Some(when) => now.duration_since(when) >= RESTART_EVERY,
    }
}

/// O comando que inicia o app de um monitor.
pub fn command(output: &str, primary: bool) -> String {
    let primary = if primary { " --primary" } else { "" };
    format!("exec clover-desktop --output '{output}'{primary}")
}

impl DesktopApps {
    /// Um processo terminou (o laço principal recolhe todos): se era um daqueles,
    /// o monitor fica sem app (e ganha outro no próximo segundo).
    pub fn exited(&mut self, pid: u32) {
        let found = self
            .running
            .iter()
            .find(|(_, p)| **p == pid)
            .map(|(n, _)| n.clone());
        if let Some(output) = found {
            tracing::info!("desktop: clover-desktop on {output} exited");
            self.running.remove(&output);
        }
    }
}

/// Liga a verificação de um em um segundo (não na tela de login).
pub fn init(event_loop: &mut EventLoop<CalloopData>, state: &Clover) {
    if state.greeter || std::env::var("CLOVER_DESKTOP").as_deref() == Ok("0") {
        return;
    }
    let timer = Timer::from_duration(Duration::from_millis(200));
    let result = event_loop.handle().insert_source(timer, |_, _, data| {
        update(&mut data.state);
        TimeoutAction::ToDuration(Duration::from_secs(1))
    });
    if let Err(e) = result {
        tracing::warn!("desktop: {e}");
    }
}

/// Inicia, para e reinicia os apps conforme os monitores e a configuração.
fn update(state: &mut Clover) {
    let outputs: Vec<String> = state.space.outputs().map(|o| o.name()).collect();
    let running: Vec<String> = state.desktop_apps.running.keys().cloned().collect();
    let plan = plan(&outputs, &running, state.config.desktop.icons);
    for output in plan.stop {
        if let Some(pid) = state.desktop_apps.running.remove(&output) {
            tracing::info!("desktop: stopping clover-desktop on {output}");
            // Seguro: só manda o sinal de terminar a um processo que nós iniciamos.
            unsafe {
                libc::kill(pid as i32, libc::SIGTERM);
            }
        }
    }
    let now = Instant::now();
    for (output, primary) in plan.start {
        let last = state.desktop_apps.last_start.get(&output).copied();
        if !may_start(last, now) {
            continue;
        }
        state.desktop_apps.last_start.insert(output.clone(), now);
        if let Some(pid) = state.spawn_child(&command(&output, primary)) {
            state.desktop_apps.running.insert(output, pid);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn dois_monitores_dois_apps_o_primeiro_principal() {
        let got = plan(&names(&["HDMI-A-1", "DP-1"]), &[], true);
        assert_eq!(
            got.start,
            vec![("HDMI-A-1".to_string(), true), ("DP-1".to_string(), false)]
        );
        assert!(got.stop.is_empty());
    }

    #[test]
    fn monitor_que_saiu_perde_o_app() {
        let got = plan(&names(&["HDMI-A-1"]), &names(&["HDMI-A-1", "DP-1"]), true);
        assert_eq!(got.stop, names(&["DP-1"]));
        assert!(got.start.is_empty());
    }

    #[test]
    fn desligado_para_todos() {
        let got = plan(&names(&["HDMI-A-1"]), &names(&["HDMI-A-1"]), false);
        assert_eq!(got.stop, names(&["HDMI-A-1"]));
        assert!(got.start.is_empty());
    }

    #[test]
    fn reinicia_no_maximo_a_cada_5_segundos() {
        let now = Instant::now();
        assert!(may_start(None, now));
        assert!(!may_start(Some(now), now + Duration::from_secs(4)));
        assert!(may_start(Some(now), now + Duration::from_secs(5)));
    }

    #[test]
    fn comando() {
        assert_eq!(
            command("DP-1", true),
            "exec clover-desktop --output 'DP-1' --primary"
        );
        assert_eq!(
            command("HEADLESS-2", false),
            "exec clover-desktop --output 'HEADLESS-2'"
        );
    }

    #[test]
    fn processo_que_terminou_sai_da_lista() {
        let mut apps = DesktopApps::default();
        apps.running.insert("DP-1".into(), 42);
        apps.exited(7);
        assert_eq!(apps.running.len(), 1);
        apps.exited(42);
        assert!(apps.running.is_empty());
    }
}
