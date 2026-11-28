//! linux-dmabuf: como os apps que desenham na placa de vídeo (Firefox, Chromium,
//! Electron, jogos, players de vídeo) entregam o quadro ao compositor sem passar pela
//! memória comum. O app desenha numa área da placa e manda só a "alça" dela (um
//! dmabuf); o compositor usa essa área direto como textura. Sem este protocolo, o
//! Mesa desses apps cai para o desenho no processador (lento e pesado).
//!
//! O backend (que tem o renderizador) chama `start_dmabuf` ao iniciar: o clover anuncia
//! quais formatos a placa consegue ler e qual é a placa (o "render node"), para o app
//! desenhar na mesma.

use smithay::{
    backend::{
        allocator::dmabuf::Dmabuf,
        egl::EGLDevice,
        renderer::{ImportDma, gles::GlesRenderer},
    },
    delegate_dmabuf,
    wayland::dmabuf::{DmabufFeedbackBuilder, DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
};

use crate::state::Clover;

impl DmabufHandler for Clover {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    /// Um app criou um buffer na placa. Os formatos anunciados são os que o
    /// renderizador lê, então aceitamos; se ainda assim não der para usar, o desenho
    /// dessa janela falha no quadro (e aparece no log).
    fn dmabuf_imported(&mut self, _global: &DmabufGlobal, _dmabuf: Dmabuf, notifier: ImportNotifier) {
        let _ = notifier.successful::<Clover>();
    }
}

delegate_dmabuf!(Clover);

impl Clover {
    /// Anuncia o protocolo aos apps com os formatos e a placa do renderizador.
    pub fn start_dmabuf(&mut self, renderer: &GlesRenderer) {
        let formats = renderer.dmabuf_formats();
        let render_node = EGLDevice::device_for_display(renderer.egl_context().display())
            .ok()
            .and_then(|device| device.try_get_render_node().ok().flatten());
        let dh = self.display_handle.clone();
        // Com a placa informada (versão 4 do protocolo), o Mesa do app sabe onde
        // desenhar; sem ela, só a lista de formatos (versão 3).
        let feedback = render_node.and_then(|node| {
            DmabufFeedbackBuilder::new(node.dev_id(), formats.clone())
                .build()
                .ok()
        });
        let global = match feedback {
            Some(feedback) => self
                .dmabuf_state
                .create_global_with_default_feedback::<Clover>(&dh, &feedback),
            None => self.dmabuf_state.create_global::<Clover>(&dh, formats),
        };
        tracing::info!("linux-dmabuf ready (render node: {render_node:?})");
        self.dmabuf_global = Some(global);
    }
}
