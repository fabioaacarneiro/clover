//! Prints de tela das teclas do Windows 10 (PrtSc, Win+PrtSc, Alt+PrtSc) e do recorte:
//! juntar os monitores numa imagem, escurecer, escolher o nome do arquivo.
//!
//! As funções daqui são puras (testadas). A captura dos pixels está no `render.rs`
//! (`capture_output`), e quem chama tudo é o `actions.rs`.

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
pub fn compose_outputs(images: &[OutputImage]) -> (Vec<u8>, i32, i32) {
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
        let (rgba, w, h) = compose_outputs(&[solid(0, 0, 1.0, 4, 2, 10), solid(4, 0, 1.0, 4, 2, 20)]);
        assert_eq!((w, h), (8, 2));
        assert_eq!(red_at(&rgba, w, 0, 0), 10);
        assert_eq!(red_at(&rgba, w, 7, 1), 20);
    }

    #[test]
    fn monitores_com_escalas_diferentes() {
        // O da esquerda tem escala 2: 4 pixels = 2 lógicos. O da direita começa em x=2
        // (lógico) e escala 1; na imagem, 2 × 2 = 4.
        let (rgba, w, h) = compose_outputs(&[solid(0, 0, 2.0, 4, 4, 10), solid(2, 0, 1.0, 2, 2, 20)]);
        assert_eq!((w, h), (6, 4));
        assert_eq!(red_at(&rgba, w, 3, 3), 10);
        assert_eq!(red_at(&rgba, w, 4, 0), 20);
        // Embaixo do menor ninguém cobre: preto.
        assert_eq!(red_at(&rgba, w, 5, 3), 0);
    }

    #[test]
    fn escurecer_pela_metade() {
        assert_eq!(darken(&[200, 100, 51, 255]), vec![100, 50, 25, 255]);
    }
}
