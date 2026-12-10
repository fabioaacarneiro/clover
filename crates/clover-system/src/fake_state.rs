//! O estado inventado do modo de teste (`CLOVER_SYSTEM_BACKEND=fake`): a rede
//! conectada, o Wi-Fi, o modo avião, o Bluetooth, o volume e o brilho. Fica na memória do processo, para
//! que uma ação (conectar, desligar o Wi-Fi...) apareça na próxima leitura, como no
//! sistema de verdade. Nada do sistema é lido nem mudado.

use std::sync::{Mutex, OnceLock};

pub struct FakeState {
    /// A rede Wi-Fi conectada (começa em "Home").
    pub connected: Option<String>,
    pub wifi_on: bool,
    pub airplane: bool,
    pub bluetooth_on: bool,
    /// Volume (0.0 a 1.0) e mudo.
    pub volume: f32,
    pub muted: bool,
    /// Brilho em porcentagem (`None` = sem luz de fundo).
    pub brightness: Option<u8>,
}

fn state() -> &'static Mutex<FakeState> {
    static STATE: OnceLock<Mutex<FakeState>> = OnceLock::new();
    STATE.get_or_init(|| {
        Mutex::new(FakeState {
            connected: Some("Home".into()),
            wifi_on: true,
            airplane: false,
            bluetooth_on: true,
            volume: 0.5,
            muted: false,
            // `CLOVER_FAKE_BRIGHTNESS=0`: o teste de um computador sem luz de fundo.
            brightness: if std::env::var("CLOVER_FAKE_BRIGHTNESS").as_deref() == Ok("0") {
                None
            } else {
                Some(50)
            },
        })
    })
}

/// Lê ou muda o estado inventado.
pub fn with<T>(f: impl FnOnce(&mut FakeState) -> T) -> T {
    let mut guard = state().lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut guard)
}
