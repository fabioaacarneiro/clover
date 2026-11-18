//! Os ícones que os apps mandam em pixels (`IconPixmap`): uma lista de imagens em
//! vários tamanhos, cada uma em ARGB32 na "ordem da rede" (bytes A, R, G, B).
//! Aqui viram RGBA com as cores já multiplicadas pela transparência (o formato do
//! `tiny-skia`, que desenha o painel). Puro: fácil de testar.

/// Uma imagem pronta: `rgba` tem `width × height × 4` bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Icon {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Uma imagem como chega pelo D-Bus: (largura, altura, bytes ARGB).
pub type RawPixmap = (i32, i32, Vec<u8>);

/// A imagem mais adequada para `wanted` pixels (a menor que ainda é maior ou igual;
/// sem nenhuma assim, a maior), já convertida. `None` se nenhuma for válida.
pub fn best_icon(pixmaps: &[RawPixmap], wanted: u32) -> Option<Icon> {
    let valid = pixmaps
        .iter()
        .filter(|(w, h, data)| *w > 0 && *h > 0 && data.len() == (*w as usize) * (*h as usize) * 4);
    let mut sorted: Vec<&RawPixmap> = valid.collect();
    sorted.sort_by_key(|(w, _, _)| *w);
    let big_enough = sorted.iter().find(|(w, _, _)| *w as u32 >= wanted);
    let chosen = big_enough.or(sorted.last())?;
    Some(argb_to_rgba(chosen.0 as u32, chosen.1 as u32, &chosen.2))
}

/// ARGB (ordem da rede) → RGBA pré-multiplicado.
pub fn argb_to_rgba(width: u32, height: u32, argb: &[u8]) -> Icon {
    let mut rgba = Vec::with_capacity(argb.len());
    for px in argb.as_chunks::<4>().0 {
        let (a, r, g, b) = (px[0] as u32, px[1] as u32, px[2] as u32, px[3] as u32);
        let premultiply = |c: u32| ((c * a + 127) / 255) as u8;
        rgba.extend_from_slice(&[premultiply(r), premultiply(g), premultiply(b), a as u8]);
    }
    Icon { width, height, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(size: i32, argb: [u8; 4]) -> RawPixmap {
        (size, size, argb.repeat((size * size) as usize))
    }

    #[test]
    fn converte_a_ordem_e_a_transparencia() {
        let icon = argb_to_rgba(1, 2, &[255, 10, 20, 30, 128, 200, 100, 0]);
        assert_eq!(icon.rgba, [10, 20, 30, 255, 100, 50, 0, 128]);
    }

    #[test]
    fn escolhe_o_tamanho() {
        let list = [
            solid(16, [255, 1, 0, 0]),
            solid(48, [255, 2, 0, 0]),
            solid(32, [255, 3, 0, 0]),
        ];
        assert_eq!(best_icon(&list, 24).unwrap().width, 32);
        assert_eq!(best_icon(&list, 16).unwrap().width, 16);
        // Pedindo maior que todas: a maior.
        assert_eq!(best_icon(&list, 64).unwrap().width, 48);
        // Tamanho errado dos bytes: ignorada.
        assert_eq!(best_icon(&[(4, 4, vec![0; 3])], 16), None);
        assert_eq!(best_icon(&[], 16), None);
    }
}
