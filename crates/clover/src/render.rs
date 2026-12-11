//! Monta os elementos de cada quadro (da frente para o fundo) e desenha.

use smithay::{
    backend::renderer::{
        damage::OutputDamageTracker,
        element::{
            AsRenderElements,
            memory::MemoryRenderBufferRenderElement,
            solid::SolidColorRenderElement,
            surface::WaylandSurfaceRenderElement,
            utils::{Relocate, RelocateRenderElement},
        },
        gles::{GlesRenderer, GlesTarget},
    },
    output::Output,
    render_elements,
    utils::{Physical, Rectangle, Scale, Size},
};

use crate::handlers::layer_shell;
use crate::state::Clover;
use crate::window_data::surface_origin;

render_elements! {
    pub CloverElement<=GlesRenderer>;
    Surface=WaylandSurfaceRenderElement<GlesRenderer>,
    Memory=MemoryRenderBufferRenderElement<GlesRenderer>,
    Solid=SolidColorRenderElement,
    Piece=crate::list_render::PieceTexture,
}

impl Clover {
    /// Elementos de todas as janelas, da de cima para a de baixo. Cada janela:
    /// conteúdo (com popups) e logo atrás a moldura.
    pub fn build_elements(&mut self, renderer: &mut GlesRenderer, scale: f64) -> Vec<CloverElement> {
        let mut out = Vec::new();
        self.list_cache.next_frame();
        // Win+PrtSc: a tela escurece um instante (a imagem congelada, por cima de tudo).
        if let Some(flash) = &self.flash {
            flash.dark_elements(renderer, scale, &mut out);
            return out;
        }
        // Bloqueada: só a tela de bloqueio e o papel de parede (nenhuma janela).
        // O aviso das teclas de volume e brilho fica por cima de tudo (também da
        // tela de bloqueio: as teclas funcionam nela, como no Windows 10).
        self.osd_elements(renderer, scale, &mut out);
        if self.is_locked() {
            self.lock_elements(renderer, scale, &mut out);
            self.wallpaper_elements(renderer, scale, &mut out);
            return out;
        }
        // Recorte de tela aberto: só ele (a tela congelada cobre tudo).
        if self.snip.is_some() {
            self.snip_elements(renderer, scale, &mut out);
            return out;
        }
        // Na frente: o menu Iniciar, depois o painel, depois as janelas.
        self.switcher_elements(renderer, scale, &mut out);
        self.tray_menu_elements(renderer, scale, &mut out);
        self.start_menu_elements(renderer, scale, &mut out);
        self.calendar_elements(renderer, scale, &mut out);
        self.popup_elements(renderer, scale, &mut out);
        self.toast_elements(renderer, scale, &mut out);
        self.layer_elements(renderer, scale, &layer_shell::OVER_PANEL, &mut out);
        self.panel_elements(renderer, scale, &mut out);
        self.layer_elements(renderer, scale, &layer_shell::UNDER_PANEL, &mut out);
        self.snap_preview_elements(scale, &mut out);
        let windows: Vec<_> = self.space.elements().rev().cloned().collect();
        for w in windows {
            let Some(loc) = self.space.element_location(&w) else {
                continue;
            };
            let origin = surface_origin(&w, loc);
            let phys = origin.to_physical_precise_round(scale);
            let elems: Vec<WaylandSurfaceRenderElement<GlesRenderer>> =
                w.render_elements(renderer, phys, Scale::from(scale), 1.0);
            out.extend(elems.into_iter().map(CloverElement::from));
            if self.uses_float_frame(&w) {
                self.decoration_elements(renderer, &w, scale, &mut out);
            }
        }
        if self.mode == clover_config::WmMode::Tiling {
            self.tiling_elements(renderer, scale, &mut out);
        }
        // Barras e papéis de parede de terceiros, atrás das janelas.
        self.layer_elements(renderer, scale, &layer_shell::BEHIND_WINDOWS, &mut out);
        // Por último (atrás de tudo): o papel de parede.
        self.wallpaper_elements(renderer, scale, &mut out);
        out
    }
}

/// Onde desenhar um quadro de um monitor.
pub struct Target<'a, 'b> {
    pub fb: &'a mut GlesTarget<'b>,
    pub damage_tracker: &'a mut OutputDamageTracker,
    /// Idade do buffer (0 = desenhar tudo).
    pub age: usize,
    pub output: &'a Output,
    pub size: Size<i32, Physical>,
    /// O alvo está de cabeça para baixo (janela winit).
    pub flipped: bool,
    /// Desenhar a seta do mouse.
    pub with_cursor: bool,
}

impl Clover {
    /// O contorno azul de 2 px do Aero Snap (sem transparência: só a borda).
    fn snap_preview_elements(&mut self, scale: f64, out: &mut Vec<CloverElement>) {
        let Some(rect) = self.snap_preview else { return };
        let color = self.config.theme.colors.accent.to_f32();
        let rects = crate::decorations::border_rects(rect, 2);
        for (buffer, r) in self.snap_preview_buffers.iter_mut().zip(rects) {
            out.push(crate::decorations::solid_strip(buffer, r, scale, color).into());
        }
    }
}

/// Elemento movido para as coordenadas de um monitor (o canto dele vira 0,0).
pub type OutputElement = RelocateRenderElement<CloverElement>;

impl Clover {
    /// Tudo o que aparece num monitor, já nas coordenadas dele. `with_cursor`: desenhar
    /// a seta do mouse (na sessão de verdade; na janela, quem desenha é o desktop).
    pub fn elements_for_output(
        &mut self,
        renderer: &mut GlesRenderer,
        output: &Output,
        with_cursor: bool,
    ) -> Vec<OutputElement> {
        let scale = output.current_scale().fractional_scale();
        let mut elements = Vec::new();
        if with_cursor {
            elements.extend(self.cursor_elements(renderer, scale));
        }
        elements.extend(self.build_elements(renderer, scale));
        // Os elementos foram feitos na posição da área de trabalho inteira; o monitor
        // começa em `location`.
        let location = output
            .current_location()
            .to_f64()
            .to_physical(scale)
            .to_i32_round::<i32>();
        elements
            .into_iter()
            .map(|e| RelocateRenderElement::from_element(e, (-location.x, -location.y), Relocate::Relative))
            .collect()
    }
}

/// Desenha um quadro de um monitor (e a captura pedida, se houver). Devolve o dano.
pub fn render_output(
    state: &mut Clover,
    renderer: &mut GlesRenderer,
    t: Target<'_, '_>,
) -> Option<Vec<Rectangle<i32, Physical>>> {
    let Target {
        fb,
        damage_tracker,
        age,
        output,
        size,
        flipped,
        with_cursor,
    } = t;
    // Tela apagada por inatividade: um quadro preto (no `--winit` e no headless; na
    // sessão de verdade o monitor é desligado, ver `backend/drm.rs`).
    let (clear, elements) = if state.idle.screen_off {
        ([0.0, 0.0, 0.0, 1.0], Vec::new())
    } else {
        let clear = state.config.theme.colors.desktop.to_f32();
        (clear, state.elements_for_output(renderer, output, with_cursor))
    };
    let shot = state.screenshot_request.take();
    // Captura: desenha o quadro inteiro (sem aproveitar o anterior) para ler tudo.
    let age = if shot.is_some() { 0 } else { age };
    let damage = match damage_tracker.render_output(renderer, fb, age, &elements, clear) {
        Ok(r) => r.damage.cloned(),
        Err(e) => {
            tracing::warn!("render failed: {e:?}");
            None
        }
    };
    if let Some(path) = shot {
        match save_screenshot(renderer, fb, size, flipped, &path) {
            Ok(()) => tracing::info!("screenshot saved to {}", path.display()),
            Err(e) => tracing::warn!("screenshot failed: {e}"),
        }
    }
    damage
}

/// Avisa os apps que o quadro saiu (eles desenham o próximo).
pub fn send_frames(state: &Clover, output: &Output) {
    let elapsed = state.start_time.elapsed();
    for w in state.space.elements() {
        w.send_frame(output, elapsed, Some(std::time::Duration::ZERO), |_, _| {
            Some(output.clone())
        });
    }
    state.send_layer_frames(output);
    // Escala fracionária: a de cada monitor para as janelas que ele mostra.
    state.send_preferred_scales(output);
}

/// Lê o quadro desenhado e salva como PNG.
fn save_screenshot(
    renderer: &mut GlesRenderer,
    fb: &GlesTarget<'_>,
    size: Size<i32, Physical>,
    flipped: bool,
    path: &std::path::Path,
) -> Result<(), String> {
    let rgba = read_frame(renderer, fb, size, flipped)?;
    save_png(rgba, size.w as u32, size.h as u32, path)
}

/// Os pixels do quadro desenhado (RGBA, de cima para baixo, sem transparência).
pub fn read_frame(
    renderer: &mut GlesRenderer,
    fb: &GlesTarget<'_>,
    size: Size<i32, Physical>,
    flipped: bool,
) -> Result<Vec<u8>, String> {
    use smithay::backend::{allocator::Fourcc, renderer::ExportMem};
    let region = Rectangle::from_size((size.w, size.h).into());
    let mapping = renderer
        .copy_framebuffer(fb, region, Fourcc::Abgr8888)
        .map_err(|e| format!("{e:?}"))?;
    let bytes = renderer.map_texture(&mapping).map_err(|e| format!("{e:?}"))?;
    let (w, h) = (size.w as usize, size.h as usize);
    let mut rgba = Vec::with_capacity(w * h * 4);
    if flipped {
        // O OpenGL lê de baixo para cima na janela: inverte as linhas.
        for row in (0..h).rev() {
            rgba.extend_from_slice(&bytes[row * w * 4..(row + 1) * w * 4]);
        }
    } else {
        rgba.extend_from_slice(&bytes[..w * h * 4]);
    }
    for px in rgba.as_chunks_mut::<4>().0 {
        px[3] = 255;
    }
    Ok(rgba)
}

/// Grava pixels RGBA como PNG.
pub fn save_png(rgba: Vec<u8>, w: u32, h: u32, path: &std::path::Path) -> Result<(), String> {
    let pm = clover_draw::Pixmap::from_vec(rgba, clover_draw::IntSize::from_wh(w, h).ok_or("size")?)
        .ok_or("pixmap")?;
    // Grava ao lado e renomeia: quem espera o arquivo (os testes) nunca lê uma
    // captura pela metade.
    let partial = path.with_extension("png.part");
    pm.save_png(&partial).map_err(|e| e.to_string())?;
    std::fs::rename(&partial, path).map_err(|e| e.to_string())
}

/// Uma tela fora da tela para capturas (D28): um monitor desenhado de novo numa
/// textura, com ou sem a seta do mouse, igual nos três backends. Fica guardada entre
/// os quadros para o dano dizer o que mudou desde a última captura.
pub struct CaptureCanvas {
    texture: smithay::backend::renderer::gles::GlesTexture,
    tracker: OutputDamageTracker,
    size: Size<i32, Physical>,
    drawn: bool,
}

impl CaptureCanvas {
    /// Uma tela do tamanho do monitor (em pixels físicos).
    pub fn new(renderer: &mut GlesRenderer, output: &Output) -> Result<CaptureCanvas, String> {
        use smithay::backend::{allocator::Fourcc, renderer::Offscreen};
        let size = output.current_mode().ok_or("output without mode")?.size;
        let texture = renderer
            .create_buffer(Fourcc::Abgr8888, (size.w, size.h).into())
            .map_err(|e| format!("{e:?}"))?;
        Ok(CaptureCanvas {
            texture,
            tracker: OutputDamageTracker::from_output(output),
            size,
            drawn: false,
        })
    }

    /// A tela ainda serve para o monitor (o tamanho não mudou).
    pub fn fits(&self, output: &Output) -> bool {
        output.current_mode().map(|m| m.size) == Some(self.size)
    }

    pub fn size(&self) -> Size<i32, Physical> {
        self.size
    }
}

/// Desenha o monitor na tela de captura. Devolve o dano desde a última vez (a tela
/// inteira na primeira). Tela apagada por inatividade: um quadro preto.
pub fn draw_capture(
    state: &mut Clover,
    renderer: &mut GlesRenderer,
    output: &Output,
    canvas: &mut CaptureCanvas,
    with_cursor: bool,
) -> Result<Vec<Rectangle<i32, Physical>>, String> {
    use smithay::backend::renderer::Bind;
    let (clear, elements) = if state.idle.screen_off {
        ([0.0, 0.0, 0.0, 1.0], Vec::new())
    } else {
        let clear = state.config.theme.colors.desktop.to_f32();
        (clear, state.elements_for_output(renderer, output, with_cursor))
    };
    let age = if canvas.drawn { 1 } else { 0 };
    let mut fb = renderer.bind(&mut canvas.texture).map_err(|e| format!("{e:?}"))?;
    let result = canvas
        .tracker
        .render_output(renderer, &mut fb, age, &elements, clear)
        .map_err(|e| format!("{e:?}"))?;
    canvas.drawn = true;
    Ok(result.damage.cloned().unwrap_or_default())
}

/// Os pixels RGBA da tela de captura (de cima para baixo).
pub fn read_capture(renderer: &mut GlesRenderer, canvas: &mut CaptureCanvas) -> Result<Vec<u8>, String> {
    use smithay::backend::renderer::Bind;
    let size = canvas.size;
    let fb = renderer.bind(&mut canvas.texture).map_err(|e| format!("{e:?}"))?;
    read_frame(renderer, &fb, size, false)
}
