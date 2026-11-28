//! O estado do sistema (rede, Bluetooth, volume, bateria) para o painel, lido por
//! um processo de fundo a cada 5 segundos (as ferramentas levam um instante; a tela
//! não pode travar esperando). O resultado chega pelo canal do laço de eventos.

use std::time::Duration;

use smithay::reexports::calloop::{EventLoop, channel};

use crate::backend::CalloopData;

/// De quanto em quanto tempo ler.
const EVERY: Duration = Duration::from_secs(5);

pub fn start(event_loop: &mut EventLoop<CalloopData>) {
    let (sender, receiver) = channel::channel::<clover_system::Status>();
    std::thread::spawn(move || {
        loop {
            if sender.send(clover_system::read_status()).is_err() {
                return; // o clover terminou
            }
            std::thread::sleep(EVERY);
        }
    });
    let result = event_loop.handle().insert_source(receiver, |event, _, data| {
        if let channel::Event::Msg(status) = event
            && status != data.state.system
        {
            data.state.system = status;
            data.state.dirty = true;
        }
    });
    if let Err(e) = result {
        tracing::warn!("system status: {e}");
    }
}
