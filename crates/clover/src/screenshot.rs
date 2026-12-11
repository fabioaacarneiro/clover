//! Prints de tela das teclas do Windows 10 (PrtSc, Win+PrtSc, Alt+PrtSc) e do recorte:
//! juntar os monitores numa imagem, escurecer, escolher o nome do arquivo, gravar e
//! pôr na área de transferência.
//!
//! As contas (nome, juntar, escurecer) são funções puras com teste. A captura dos
//! pixels precisa da placa de vídeo e fica no `capture.rs`; as teclas só pedem
//! (`Clover::request_screenshot`).

use std::io::Write;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::wayland::selection::data_device::set_data_device_selection;

use crate::state::Clover;

/// Quanto tempo a tela fica escurecida depois do Win+PrtSc.
const FLASH_TIME: Duration = Duration::from_millis(250);

/// Pasta dos prints dentro do HOME, como no Windows 10.
pub const SCREENSHOTS_DIR: &str = "Pictures/Screenshots";

/// Nome do próximo print: `Screenshot (N).png` com o menor N (a partir de 1) que
/// ainda não está entre os `existing` (nomes dos arquivos da pasta).
pub fn next_screenshot_name(existing: &[String]) -> String {
    let mut n = 1;
    loop {
        let name = format!("Screenshot ({n}).png");
        if !existing.contains(&name) {
            return name;
        }
        n += 1;
    }
}

/// A imagem de um monitor, para juntar com as outras.
pub struct OutputImage {
    /// Posição do monitor no arranjo (lógica, como no `config.lua`).
    pub x: i32,
    pub y: i32,
    pub scale: f64,
    /// Tamanho em pixels físicos.
    pub width: i32,
    pub height: i32,
    /// RGBA, de cima para baixo.
    pub rgba: Vec<u8>,
}

/// Junta os monitores numa imagem só, nas posições do arranjo. A posição de cada um
/// é a lógica vezes a maior escala (assim um monitor de escala maior não cobre o
/// vizinho). Devolve (RGBA, largura, altura); o que nenhum monitor cobre fica preto.
pub fn compose_outputs(images: &[&OutputImage]) -> (Vec<u8>, i32, i32) {
    let mut max_scale: f64 = 1.0;
    let (mut min_x, mut min_y) = (i32::MAX, i32::MAX);
    for img in images {
        max_scale = max_scale.max(img.scale);
        min_x = min_x.min(img.x);
        min_y = min_y.min(img.y);
    }
    // Cantos de cada monitor na imagem final.
    let mut places = Vec::new();
    let (mut width, mut height) = (0, 0);
    for img in images {
        let left = ((img.x - min_x) as f64 * max_scale).round() as i32;
        let top = ((img.y - min_y) as f64 * max_scale).round() as i32;
        width = width.max(left + img.width);
        height = height.max(top + img.height);
        places.push((left, top));
    }
    let mut out = vec![0u8; (width * height * 4) as usize];
    // Fundo preto opaco.
    for px in out.chunks_mut(4) {
        px[3] = 255;
    }
    for (img, (left, top)) in images.iter().zip(places) {
        let row_bytes = img.width as usize * 4;
        for row in 0..img.height {
            let from = row as usize * row_bytes;
            let to = (((top + row) * width + left) * 4) as usize;
            out[to..to + row_bytes].copy_from_slice(&img.rgba[from..from + row_bytes]);
        }
    }
    (out, width, height)
}

/// A imagem escurecida do recorte: cada cor pela metade (sem transparência: é outra
/// imagem, desenhada por cima, D7).
pub fn darken(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(rgba.len());
    for px in rgba.chunks(4) {
        out.extend_from_slice(&[px[0] / 2, px[1] / 2, px[2] / 2, 255]);
    }
    out
}

/// Codifica pixels RGBA (opacos) como PNG.
pub fn encode_png(rgba: Vec<u8>, width: i32, height: i32) -> Result<Vec<u8>, String> {
    let size = clover_draw::IntSize::from_wh(width as u32, height as u32).ok_or("empty image")?;
    let pixmap = clover_draw::Pixmap::from_vec(rgba, size).ok_or("bad image size")?;
    pixmap.encode_png().map_err(|e| e.to_string())
}

/// A pasta dos prints (`~/Pictures/Screenshots`), criada se precisar.
fn screenshots_dir() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|_| "HOME is not set")?;
    let dir = PathBuf::from(home).join(SCREENSHOTS_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    Ok(dir)
}

/// Grava o PNG em `~/Pictures/Screenshots/Screenshot (N).png`. Devolve o caminho.
pub fn save_png_file(png: &[u8]) -> Result<PathBuf, String> {
    let dir = screenshots_dir()?;
    let mut existing = Vec::new();
    if let Ok(entries) = std::fs::read_dir(&dir) {
        for entry in entries.flatten() {
            existing.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    let path = dir.join(next_screenshot_name(&existing));
    std::fs::write(&path, png).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// O texto entre aspas simples para o `sh` (um nome como `Screenshot (1).png` tem
/// espaço e parênteses). Uma aspa simples dentro vira `'\''`.
pub fn shell_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// Escreve o PNG para o app que colou. Numa thread: um app lento para ler não trava
/// o compositor.
pub fn send_png(fd: std::os::fd::OwnedFd, png: Arc<Vec<u8>>) {
    std::thread::spawn(move || {
        let mut file = std::fs::File::from(fd);
        if let Err(e) = file.write_all(&png) {
            tracing::debug!("clipboard: write failed: {e}");
        }
    });
}

impl Clover {
    /// Pede um print (as teclas não têm a placa de vídeo: quem captura é o
    /// `capture.rs`, no fim do próximo quadro).
    pub fn request_screenshot(&mut self, kind: clover_config::ScreenshotArg) {
        self.screenshot_pending = Some(kind);
        self.dirty = true;
    }

    /// O clover passa a ser dono da área de transferência, com uma imagem PNG.
    pub fn copy_png_to_clipboard(&mut self, png: Vec<u8>) {
        set_data_device_selection(
            &self.display_handle,
            &self.seat,
            vec!["image/png".to_string()],
            Some(Arc::new(png)),
        );
    }

    /// O clique no aviso do recorte: grava em `~/Pictures/Screenshots` e abre no
    /// programa padrão de imagens. `snip` é o arquivo temporário do recorte.
    pub fn save_and_open_snip(&mut self, snip: &std::path::Path) {
        let png = match std::fs::read(snip) {
            Ok(png) => png,
            Err(e) => return tracing::warn!("snip: {}: {e}", snip.display()),
        };
        let _ = std::fs::remove_file(snip);
        let path = match save_png_file(&png) {
            Ok(path) => path,
            Err(e) => return tracing::warn!("snip: {e}"),
        };
        tracing::info!("snip saved to {}", path.display());
        let path = path.to_string_lossy().into_owned();
        // Nos testes nada é aberto de verdade: a ação vai para `~/system.log`.
        if clover_system::fake() {
            clover_system::run("xdg-open", &[&path]);
        } else {
            self.spawn(&format!("xdg-open {}", shell_quote(&path)));
        }
    }

    /// A tela escurece um instante (Win+PrtSc), com a imagem congelada escura.
    pub fn flash_screen(&mut self, frozen: crate::frozen::FrozenScreen) {
        self.flash = Some(frozen);
        self.dirty = true;
        let inserted = self
            .loop_handle
            .insert_source(Timer::from_duration(FLASH_TIME), |_, _, data| {
                data.state.flash = None;
                data.state.dirty = true;
                TimeoutAction::Drop
            });
        if let Err(e) = inserted {
            tracing::warn!("flash timer: {e}");
            self.flash = None;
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
    fn nome_do_proximo_print() {
        assert_eq!(next_screenshot_name(&[]), "Screenshot (1).png");
        let two = names(&["Screenshot (1).png", "Screenshot (2).png", "foto.png"]);
        assert_eq!(next_screenshot_name(&two), "Screenshot (3).png");
        // Um buraco na sequência é aproveitado, como no Windows.
        let gap = names(&["Screenshot (1).png", "Screenshot (3).png"]);
        assert_eq!(next_screenshot_name(&gap), "Screenshot (2).png");
    }

    fn solid(x: i32, y: i32, scale: f64, w: i32, h: i32, red: u8) -> OutputImage {
        let mut rgba = Vec::new();
        for _ in 0..w * h {
            rgba.extend_from_slice(&[red, 0, 0, 255]);
        }
        OutputImage {
            x,
            y,
            scale,
            width: w,
            height: h,
            rgba,
        }
    }

    fn red_at(rgba: &[u8], width: i32, x: i32, y: i32) -> u8 {
        rgba[((y * width + x) * 4) as usize]
    }

    #[test]
    fn monitores_lado_a_lado() {
        let (rgba, w, h) = compose_outputs(&[&solid(0, 0, 1.0, 4, 2, 10), &solid(4, 0, 1.0, 4, 2, 20)]);
        assert_eq!((w, h), (8, 2));
        assert_eq!(red_at(&rgba, w, 0, 0), 10);
        assert_eq!(red_at(&rgba, w, 7, 1), 20);
    }

    #[test]
    fn monitores_com_escalas_diferentes() {
        // O da esquerda tem escala 2: 4 pixels = 2 lógicos. O da direita começa em x=2
        // (lógico) e escala 1; na imagem, 2 × 2 = 4.
        let (rgba, w, h) = compose_outputs(&[&solid(0, 0, 2.0, 4, 4, 10), &solid(2, 0, 1.0, 2, 2, 20)]);
        assert_eq!((w, h), (6, 4));
        assert_eq!(red_at(&rgba, w, 3, 3), 10);
        assert_eq!(red_at(&rgba, w, 4, 0), 20);
        // Embaixo do menor ninguém cobre: preto.
        assert_eq!(red_at(&rgba, w, 5, 3), 0);
    }

    #[test]
    fn aspas_para_o_sh() {
        assert_eq!(
            shell_quote("/home/a/Screenshot (1).png"),
            "'/home/a/Screenshot (1).png'"
        );
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
    }

    #[test]
    fn escurecer_pela_metade() {
        assert_eq!(darken(&[200, 100, 51, 255]), vec![100, 50, 25, 255]);
    }
}
