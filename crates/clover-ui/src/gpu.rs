//! O desenhista da placa de vídeo (decisão D23): desenha a lista do quadro
//! (`DrawList`) com OpenGL ES 2 numa janela Wayland, pelo EGL.
//!
//! Como funciona:
//! - tudo vira retângulos texturizados (dois triângulos), juntados num "lote" e
//!   mandados à placa de uma vez;
//! - o **atlas** é uma textura grande só de cobertura (0 = nada, 255 = cheio), onde
//!   cada texto e cada letra do terminal é rasterizado **uma vez** (pelo
//!   `cosmic-text`, no processador); nos quadros seguintes a placa só copia e pinta
//!   com a cor pedida. Um cantinho do atlas é cheio: os retângulos usam ele;
//! - imagens (ícones, miniaturas) viram texturas próprias, guardadas pelo conteúdo;
//! - os recortes (áreas que rolam) usam a "tesoura" da placa (`scissor`).
//!
//! As chamadas do OpenGL e do EGL são `unsafe` (código C de fora): cada bloco diz por
//! que é seguro. Qualquer erro aqui faz a janela voltar ao plano B (processador).

use std::collections::HashMap;
use std::ffi::c_void;
use std::hash::{Hash, Hasher};

use clover_draw::draw_list::{DrawList, Item};
use clover_draw::text::{GlyphMask, Style, Text};
use clover_draw::{Color, Pixmap};
use glow::HasContext;
use khronos_egl as egl;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{Connection, Proxy};
use wayland_egl::WlEglSurface;

/// Lado do atlas, em pixels.
const ATLAS: i32 = 2048;
/// Imagens que ficam tantos quadros sem uso saem da placa.
const IMAGE_LIFETIME: u64 = 300;
/// Números por vértice: x, y, u, v, r, g, b, a.
const FLOATS_PER_VERTEX: usize = 8;

type Egl = egl::DynamicInstance<egl::EGL1_4>;

const VERTEX_SHADER: &str = "
attribute vec2 a_pos;
attribute vec2 a_uv;
attribute vec4 a_color;
uniform vec2 u_screen;
varying vec2 v_uv;
varying vec4 v_color;
void main() {
    v_uv = a_uv;
    v_color = a_color;
    gl_Position = vec4(a_pos.x / u_screen.x * 2.0 - 1.0, 1.0 - a_pos.y / u_screen.y * 2.0, 0.0, 1.0);
}";

/// Máscara: a cobertura do atlas vezes a cor. Imagem: a textura como está (já com a
/// transparência multiplicada, como o tiny-skia guarda).
const FRAGMENT_SHADER: &str = "
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
uniform sampler2D u_tex;
uniform float u_image;
varying vec2 v_uv;
varying vec4 v_color;
void main() {
    vec4 t = texture2D(u_tex, v_uv);
    if (u_image > 0.5) {
        gl_FragColor = t;
    } else {
        float a = t.a * v_color.a;
        gl_FragColor = vec4(v_color.rgb * a, a);
    }
}";

/// Um lugar no atlas.
#[derive(Clone, Copy, Debug)]
struct Region {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    /// Onde a máscara começa em relação ao ponto pedido.
    left: i32,
    top: i32,
}

/// O atlas: as máscaras arrumadas em prateleiras (linhas da altura da maior).
struct Atlas {
    texture: glow::Texture,
    regions: HashMap<u64, Region>,
    /// Onde cabe a próxima: x na prateleira, topo da prateleira, altura dela.
    shelf_x: i32,
    shelf_y: i32,
    shelf_h: i32,
}

/// Uma imagem na placa.
struct ImageTexture {
    texture: glow::Texture,
    last_used: u64,
}

/// O que está sendo juntado para mandar à placa de uma vez.
#[derive(Clone, Copy, PartialEq)]
enum BatchTexture {
    Atlas,
    Image(glow::Texture),
}

pub struct Gpu {
    egl: Egl,
    display: egl::Display,
    context: egl::Context,
    surface: egl::Surface,
    /// A janela EGL do Wayland (tem que viver mais que a `surface`).
    window: WlEglSurface,
    gl: glow::Context,
    program: glow::Program,
    buffer: glow::Buffer,
    u_screen: Option<glow::UniformLocation>,
    u_image: Option<glow::UniformLocation>,
    atlas: Atlas,
    images: HashMap<u64, ImageTexture>,
    frame: u64,
    size: (i32, i32),
    // O lote atual.
    vertices: Vec<f32>,
    batch: BatchTexture,
}

impl Gpu {
    /// Liga o OpenGL ES na superfície da janela. Erro = sem placa (plano B).
    pub fn new(conn: &Connection, surface: &WlSurface, width: i32, height: i32) -> Result<Gpu, String> {
        // Seguro: carrega a libEGL do sistema; só usamos as funções do EGL 1.4.
        let egl = unsafe { Egl::load_required() }.map_err(|e| format!("libEGL: {e}"))?;
        let display_ptr = conn.backend().display_ptr() as *mut c_void;
        // Seguro: o ponteiro é o da conexão Wayland aberta, que vive mais que a janela.
        let display = unsafe { egl.get_display(display_ptr) }.ok_or("no EGL display")?;
        egl.initialize(display)
            .map_err(|e| format!("eglInitialize: {e}"))?;
        egl.bind_api(egl::OPENGL_ES_API).map_err(|e| e.to_string())?;
        let attributes = [
            egl::RED_SIZE,
            8,
            egl::GREEN_SIZE,
            8,
            egl::BLUE_SIZE,
            8,
            egl::ALPHA_SIZE,
            8,
            egl::SURFACE_TYPE,
            egl::WINDOW_BIT,
            egl::RENDERABLE_TYPE,
            egl::OPENGL_ES2_BIT,
            egl::NONE,
        ];
        let config = egl
            .choose_first_config(display, &attributes)
            .map_err(|e| e.to_string())?
            .ok_or("no EGL config")?;
        let context_attributes = [egl::CONTEXT_CLIENT_VERSION, 2, egl::NONE];
        let context = egl
            .create_context(display, config, None, &context_attributes)
            .map_err(|e| format!("eglCreateContext: {e}"))?;
        let window =
            WlEglSurface::new(surface.id(), width.max(1), height.max(1)).map_err(|e| e.to_string())?;
        // Seguro: `window` é uma janela EGL válida e fica guardada junto (vive mais).
        let egl_surface = unsafe {
            egl.create_window_surface(display, config, window.ptr() as egl::NativeWindowType, None)
        }
        .map_err(|e| format!("eglCreateWindowSurface: {e}"))?;
        egl.make_current(display, Some(egl_surface), Some(egl_surface), Some(context))
            .map_err(|e| e.to_string())?;
        // Não esperar o quadro anterior na troca: o laço da janela não pode travar.
        let _ = egl.swap_interval(display, 0);
        // Seguro: o contexto acabou de ficar "atual" nesta thread; os endereços vêm do EGL.
        let gl = unsafe {
            glow::Context::from_loader_function(|name| {
                egl.get_proc_address(name)
                    .map_or(std::ptr::null(), |f| f as *const c_void)
            })
        };
        let (program, buffer, atlas_texture) = setup(&gl)?;
        // Seguro: o programa acabou de ser criado neste contexto.
        let (u_screen, u_image) = unsafe {
            (
                gl.get_uniform_location(program, "u_screen"),
                gl.get_uniform_location(program, "u_image"),
            )
        };
        let mut gpu = Gpu {
            egl,
            display,
            context,
            surface: egl_surface,
            window,
            gl,
            program,
            buffer,
            u_screen,
            u_image,
            atlas: Atlas {
                texture: atlas_texture,
                regions: HashMap::new(),
                shelf_x: 0,
                shelf_y: 0,
                shelf_h: 0,
            },
            images: HashMap::new(),
            frame: 0,
            size: (width, height),
            vertices: Vec::new(),
            batch: BatchTexture::Atlas,
        };
        gpu.reset_atlas();
        Ok(gpu)
    }

    /// Desenha a lista e entrega o quadro ao clover.
    pub fn render(&mut self, list: &DrawList, text: &mut Text) -> Result<(), String> {
        let (w, h) = (list.width as i32, list.height as i32);
        if (w, h) != self.size {
            self.window.resize(w, h, 0, 0);
            self.size = (w, h);
        }
        self.frame += 1;
        self.begin_frame(w, h);
        let mut clips: Vec<[i32; 4]> = Vec::new();
        for item in &list.items {
            match item {
                Item::Rect { x, y, w, h, color } => {
                    self.use_texture(BatchTexture::Atlas);
                    // O cantinho cheio do atlas (o pixel do meio dele).
                    let uv = [0.5 / ATLAS as f32; 2];
                    self.quad([*x, *y, *w, *h], [uv[0], uv[1], uv[0], uv[1]], *color);
                }
                Item::Text {
                    x,
                    y,
                    text: content,
                    family,
                    size,
                    color,
                    max_w,
                } => {
                    let key = text_key(content, family, *size, *max_w);
                    let style = Style {
                        family,
                        size: *size,
                        color: *color,
                    };
                    let region = self.region(key, || text.mask(content, *max_w, &style));
                    if let Some(region) = region {
                        self.draw_region(region, *x, *y, *color);
                    }
                }
                Item::Mask {
                    x,
                    y,
                    key,
                    mask,
                    color,
                } => {
                    // As máscaras do app (letras do terminal) num espaço de chaves à parte.
                    let key = key.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x4D41_534B;
                    if let Some(region) = self.region(key, || (**mask).clone()) {
                        self.draw_region(region, *x, *y, *color);
                    }
                }
                Item::Image { x, y, image } => {
                    let texture = self.image_texture(image)?;
                    self.use_texture(BatchTexture::Image(texture));
                    let (iw, ih) = (image.width() as i32, image.height() as i32);
                    self.quad([*x, *y, iw, ih], [0.0, 0.0, 1.0, 1.0], Color::hex(0xFFFFFF));
                }
                Item::ClipStart { x, y, w, h } => {
                    let clip = match clips.last() {
                        Some(outer) => intersect(*outer, [*x, *y, *w, *h]),
                        None => [*x, *y, *w, *h],
                    };
                    clips.push(clip);
                    self.set_clip(Some(clip));
                }
                Item::ClipEnd => {
                    clips.pop();
                    self.set_clip(clips.last().copied());
                }
            }
        }
        self.flush();
        self.evict_images();
        self.egl
            .swap_buffers(self.display, self.surface)
            .map_err(|e| format!("eglSwapBuffers: {e}"))
    }

    fn begin_frame(&mut self, w: i32, h: i32) {
        let gl = &self.gl;
        // Seguro: o contexto é o desta janela e está atual nesta thread (só há uma).
        unsafe {
            gl.viewport(0, 0, w, h);
            gl.disable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            gl.clear(glow::COLOR_BUFFER_BIT);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.program));
            gl.uniform_2_f32(self.u_screen.as_ref(), w as f32, h as f32);
        }
        self.batch = BatchTexture::Atlas;
    }

    /// Uma máscara do atlas pintada com `color`, com o ponto de referência em (x, y).
    fn draw_region(&mut self, region: Region, x: i32, y: i32, color: Color) {
        self.use_texture(BatchTexture::Atlas);
        let a = ATLAS as f32;
        let uv = [
            region.x as f32 / a,
            region.y as f32 / a,
            (region.x + region.width) as f32 / a,
            (region.y + region.height) as f32 / a,
        ];
        let rect = [x + region.left, y + region.top, region.width, region.height];
        self.quad(rect, uv, color);
    }

    /// Junta um retângulo ao lote (dois triângulos).
    fn quad(&mut self, [x, y, w, h]: [i32; 4], [u0, v0, u1, v1]: [f32; 4], color: Color) {
        let (x0, y0, x1, y1) = (x as f32, y as f32, (x + w) as f32, (y + h) as f32);
        let c = [
            color.r as f32 / 255.0,
            color.g as f32 / 255.0,
            color.b as f32 / 255.0,
            color.a as f32 / 255.0,
        ];
        let corners = [
            (x0, y0, u0, v0),
            (x1, y0, u1, v0),
            (x0, y1, u0, v1),
            (x1, y0, u1, v0),
            (x1, y1, u1, v1),
            (x0, y1, u0, v1),
        ];
        for (px, py, u, v) in corners {
            self.vertices
                .extend_from_slice(&[px, py, u, v, c[0], c[1], c[2], c[3]]);
        }
    }

    /// Troca a textura do lote (mandando o lote anterior antes).
    fn use_texture(&mut self, texture: BatchTexture) {
        if texture != self.batch {
            self.flush();
            self.batch = texture;
        }
    }

    /// Manda o lote à placa.
    fn flush(&mut self) {
        if self.vertices.is_empty() {
            return;
        }
        let (texture, image) = match self.batch {
            BatchTexture::Atlas => (self.atlas.texture, 0.0),
            BatchTexture::Image(texture) => (texture, 1.0),
        };
        let gl = &self.gl;
        let bytes: Vec<u8> = self.vertices.iter().flat_map(|f| f.to_ne_bytes()).collect();
        let stride = (FLOATS_PER_VERTEX * 4) as i32;
        // Seguro: contexto atual; o buffer, a textura e o programa são deste contexto,
        // e os atributos apontam para dentro dos bytes enviados logo antes.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.uniform_1_f32(self.u_image.as_ref(), image);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.buffer));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &bytes, glow::STREAM_DRAW);
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, stride, 0);
            gl.enable_vertex_attrib_array(1);
            gl.vertex_attrib_pointer_f32(1, 2, glow::FLOAT, false, stride, 8);
            gl.enable_vertex_attrib_array(2);
            gl.vertex_attrib_pointer_f32(2, 4, glow::FLOAT, false, stride, 16);
            let count = (self.vertices.len() / FLOATS_PER_VERTEX) as i32;
            gl.draw_arrays(glow::TRIANGLES, 0, count);
        }
        self.vertices.clear();
    }

    /// Liga a tesoura num retângulo (ou desliga, sem recorte).
    fn set_clip(&mut self, clip: Option<[i32; 4]>) {
        self.flush();
        let height = self.size.1;
        let gl = &self.gl;
        // Seguro: contexto atual; a tesoura só limita onde se desenha.
        unsafe {
            match clip {
                Some([x, y, w, h]) => {
                    gl.enable(glow::SCISSOR_TEST);
                    // A placa conta o y de baixo para cima.
                    gl.scissor(x, height - (y + h), w.max(0), h.max(0));
                }
                None => gl.disable(glow::SCISSOR_TEST),
            }
        }
    }

    /// O lugar da máscara `key` no atlas, rasterizando com `make` na primeira vez.
    fn region(&mut self, key: u64, make: impl FnOnce() -> GlyphMask) -> Option<Region> {
        if let Some(region) = self.atlas.regions.get(&key) {
            return Some(*region);
        }
        let mask = make();
        if mask.width == 0 || mask.height == 0 {
            return None;
        }
        let (w, h) = (mask.width as i32, mask.height as i32);
        if w + 2 > ATLAS || h + 2 > ATLAS {
            return None;
        }
        let (x, y) = match self.place(w, h) {
            Some(spot) => spot,
            None => {
                // Atlas cheio: o que já foi juntado vai à placa, e o atlas recomeça.
                self.flush();
                self.reset_atlas();
                self.place(w, h)?
            }
        };
        self.upload_mask(x, y, &mask);
        let region = Region {
            x,
            y,
            width: w,
            height: h,
            left: mask.left,
            top: mask.top,
        };
        self.atlas.regions.insert(key, region);
        Some(region)
    }

    /// Onde cabe uma máscara `w × h` (com 1 pixel de folga), nas prateleiras.
    fn place(&mut self, w: i32, h: i32) -> Option<(i32, i32)> {
        let atlas = &mut self.atlas;
        if atlas.shelf_x + w + 1 > ATLAS {
            // Prateleira cheia: começa outra embaixo.
            atlas.shelf_y += atlas.shelf_h + 1;
            atlas.shelf_x = 0;
            atlas.shelf_h = 0;
        }
        if atlas.shelf_y + h + 1 > ATLAS {
            return None;
        }
        let spot = (atlas.shelf_x, atlas.shelf_y);
        atlas.shelf_x += w + 1;
        atlas.shelf_h = atlas.shelf_h.max(h);
        Some(spot)
    }

    /// Esvazia o atlas, deixando só o cantinho cheio dos retângulos.
    fn reset_atlas(&mut self) {
        self.atlas.regions.clear();
        self.atlas.shelf_x = 4;
        self.atlas.shelf_y = 0;
        self.atlas.shelf_h = 4;
        let full = GlyphMask {
            left: 0,
            top: 0,
            width: 2,
            height: 2,
            coverage: vec![255; 4],
        };
        self.upload_mask(0, 0, &full);
    }

    fn upload_mask(&mut self, x: i32, y: i32, mask: &GlyphMask) {
        let gl = &self.gl;
        // Seguro: contexto atual; a região cabe no atlas (conferido antes) e os bytes
        // têm exatamente largura × altura.
        unsafe {
            gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas.texture));
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                x,
                y,
                mask.width as i32,
                mask.height as i32,
                glow::ALPHA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&mask.coverage)),
            );
        }
    }

    /// A textura de uma imagem (enviada na primeira vez; achada pelo conteúdo).
    fn image_texture(&mut self, image: &Pixmap) -> Result<glow::Texture, String> {
        let key = image_key(image);
        let frame = self.frame;
        if let Some(found) = self.images.get_mut(&key) {
            found.last_used = frame;
            return Ok(found.texture);
        }
        self.flush();
        let gl = &self.gl;
        // Seguro: contexto atual; os bytes são largura × altura × 4 (RGBA do tiny-skia).
        let texture = unsafe {
            let texture = gl.create_texture()?;
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            set_nearest(gl);
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 4);
            gl.tex_image_2d(
                glow::TEXTURE_2D,
                0,
                glow::RGBA as i32,
                image.width() as i32,
                image.height() as i32,
                0,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(image.data())),
            );
            texture
        };
        self.images.insert(
            key,
            ImageTexture {
                texture,
                last_used: frame,
            },
        );
        Ok(texture)
    }

    /// Tira da placa as imagens que não aparecem há um tempo.
    fn evict_images(&mut self) {
        let frame = self.frame;
        let old: Vec<u64> = self
            .images
            .iter()
            .filter(|(_, image)| frame - image.last_used > IMAGE_LIFETIME)
            .map(|(key, _)| *key)
            .collect();
        for key in old {
            if let Some(image) = self.images.remove(&key) {
                // Seguro: contexto atual; a textura é deste contexto e não está no lote.
                unsafe { self.gl.delete_texture(image.texture) };
            }
        }
    }
}

impl Drop for Gpu {
    fn drop(&mut self) {
        // A superfície EGL sai antes da janela EGL (campo `window`, que sai depois).
        let _ = self.egl.make_current(self.display, None, None, None);
        let _ = self.egl.destroy_surface(self.display, self.surface);
        let _ = self.egl.destroy_context(self.display, self.context);
    }
}

/// Programa, buffer de vértices e a textura do atlas.
fn setup(gl: &glow::Context) -> Result<(glow::Program, glow::Buffer, glow::Texture), String> {
    // Seguro: o contexto está atual nesta thread; tudo é criado nele.
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in [
            (glow::VERTEX_SHADER, VERTEX_SHADER),
            (glow::FRAGMENT_SHADER, FRAGMENT_SHADER),
        ] {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(format!("shader: {}", gl.get_shader_info_log(shader)));
            }
            gl.attach_shader(program, shader);
        }
        gl.bind_attrib_location(program, 0, "a_pos");
        gl.bind_attrib_location(program, 1, "a_uv");
        gl.bind_attrib_location(program, 2, "a_color");
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(format!("program: {}", gl.get_program_info_log(program)));
        }
        let buffer = gl.create_buffer()?;
        let atlas = gl.create_texture()?;
        gl.bind_texture(glow::TEXTURE_2D, Some(atlas));
        set_nearest(gl);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::ALPHA as i32,
            ATLAS,
            ATLAS,
            0,
            glow::ALPHA,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(None),
        );
        let uniform = gl.get_uniform_location(program, "u_tex");
        gl.use_program(Some(program));
        gl.uniform_1_i32(uniform.as_ref(), 0);
        Ok((program, buffer, atlas))
    }
}

/// Textura sem suavizar (os pixels são desenhados 1:1) e sem repetir nas bordas.
///
/// # Safety
/// Chamar com o contexto atual e a textura ligada.
unsafe fn set_nearest(gl: &glow::Context) {
    // Seguro: quem chama garante o contexto e a textura (ver acima).
    unsafe {
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MAG_FILTER, glow::NEAREST as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE as i32);
        gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE as i32);
    }
}

/// A chave de um texto no atlas (o mesmo texto, fonte e corte = a mesma máscara).
pub fn text_key(text: &str, family: &str, size: f32, max_w: Option<f32>) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut hasher);
    family.hash(&mut hasher);
    size.to_bits().hash(&mut hasher);
    max_w.map(f32::to_bits).hash(&mut hasher);
    hasher.finish()
}

/// A chave de uma imagem: o conteúdo dela (o mesmo ícone em quadros diferentes).
fn image_key(image: &Pixmap) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    image.width().hash(&mut hasher);
    image.height().hash(&mut hasher);
    image.data().hash(&mut hasher);
    hasher.finish()
}

/// A parte comum de dois retângulos `[x, y, w, h]` (vazia: largura ou altura 0).
pub fn intersect(a: [i32; 4], b: [i32; 4]) -> [i32; 4] {
    let x0 = a[0].max(b[0]);
    let y0 = a[1].max(b[1]);
    let x1 = (a[0] + a[2]).min(b[0] + b[2]);
    let y1 = (a[1] + a[3]).min(b[1] + b[3]);
    [x0, y0, (x1 - x0).max(0), (y1 - y0).max(0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recortes_dentro_de_recortes() {
        assert_eq!(intersect([0, 0, 10, 10], [5, 5, 10, 10]), [5, 5, 5, 5]);
        assert_eq!(intersect([0, 0, 10, 10], [20, 20, 5, 5])[2], 0);
    }

    #[test]
    fn chaves_de_texto() {
        assert_eq!(
            text_key("a", "sans", 12.0, None),
            text_key("a", "sans", 12.0, None)
        );
        assert_ne!(
            text_key("a", "sans", 12.0, None),
            text_key("a", "sans", 13.0, None)
        );
        assert_ne!(
            text_key("a", "sans", 12.0, None),
            text_key("a", "sans", 12.0, Some(10.0))
        );
    }
}
