//! Contas da captura de tela pelo protocolo `wlr-screencopy`, sem nada do Wayland
//! (para ler e testar fácil): que pedaço do monitor copiar, se o buffer do app serve,
//! quando recusar o pedido, recortar a imagem e o dano.
//!
//! O protocolo em si fica em `handlers/screencopy.rs`.

use smithay::utils::{Physical, Rectangle};

/// Tamanho do buffer que o clover anuncia ao app (um pixel = 4 bytes, `Xbgr8888`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BufferSpec {
    pub width: i32,
    pub height: i32,
    /// Bytes de uma linha.
    pub stride: i32,
}

impl BufferSpec {
    /// O buffer para um pedaço da tela (em pixels físicos).
    pub fn for_region(region: Rectangle<i32, Physical>) -> BufferSpec {
        BufferSpec {
            width: region.size.w,
            height: region.size.h,
            stride: region.size.w * 4,
        }
    }
}

/// O pedaço do monitor a copiar, em pixels físicos.
///
/// O app pede em coordenadas lógicas do monitor (`x`, `y`, `w`, `h`); a imagem é em
/// pixels de verdade. As bordas são arredondadas uma a uma (como no desenho) e o
/// resultado é cortado ao monitor. `None`: não sobrou nada para copiar.
pub fn physical_region(
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    output_size: (i32, i32),
    scale: f64,
) -> Option<Rectangle<i32, Physical>> {
    if w <= 0 || h <= 0 {
        return None;
    }
    let edge = |v: i32| (v as f64 * scale).round() as i32;
    let left = edge(x).clamp(0, output_size.0);
    let top = edge(y).clamp(0, output_size.1);
    let right = edge(x + w).clamp(0, output_size.0);
    let bottom = edge(y + h).clamp(0, output_size.1);
    if right <= left || bottom <= top {
        return None;
    }
    Some(Rectangle::new(
        (left, top).into(),
        (right - left, bottom - top).into(),
    ))
}

/// O monitor inteiro, em pixels físicos.
pub fn whole_output(output_size: (i32, i32)) -> Rectangle<i32, Physical> {
    Rectangle::from_size(output_size.into())
}

/// O que se sabe de um pedido de cópia na hora de atendê-lo.
#[derive(Clone, Copy, Debug)]
pub struct CopyCheck {
    /// O buffer do app tem o formato e o tamanho anunciados.
    pub buffer_ok: bool,
    /// O monitor ainda existe.
    pub output_present: bool,
    /// `general.screen_capture` no `config.lua`.
    pub capture_enabled: bool,
    /// A tela está bloqueada.
    pub locked: bool,
}

/// Por que um pedido de cópia é recusado (vai para o log); `None`: pode copiar.
pub fn refuse_reason(check: CopyCheck) -> Option<&'static str> {
    if !check.capture_enabled {
        return Some("screen capture is disabled (general.screen_capture)");
    }
    if check.locked {
        return Some("the screen is locked");
    }
    if !check.output_present {
        return Some("the output is gone");
    }
    if !check.buffer_ok {
        return Some("the buffer does not match the advertised format or size");
    }
    None
}

/// Um `copy_with_damage` espera o próximo quadro? Só quando a tela não mudou **e** o
/// app já viu a imagem atual (o primeiro pedido de um app sai na hora, mesmo com a tela
/// parada; senão o compartilhamento de tela nunca começaria). `copy` nunca espera.
pub fn should_wait(with_damage: bool, damage_is_empty: bool, client_saw_current: bool) -> bool {
    with_damage && damage_is_empty && client_saw_current
}

/// O buffer do app serve: formato `Xbgr8888` e o mesmo tamanho e passo anunciados.
pub fn buffer_ok(expected: BufferSpec, got: BufferSpec, format_is_xbgr: bool) -> bool {
    format_is_xbgr && expected == got
}

/// Recorta um pedaço de uma imagem RGBA de largura `width` (pixels).
pub fn crop_rgba(rgba: &[u8], width: i32, region: Rectangle<i32, Physical>) -> Vec<u8> {
    let row_bytes = region.size.w as usize * 4;
    let mut out = Vec::with_capacity(row_bytes * region.size.h as usize);
    for row in 0..region.size.h {
        let y = (region.loc.y + row) as usize;
        let start = (y * width as usize + region.loc.x as usize) * 4;
        out.extend_from_slice(&rgba[start..start + row_bytes]);
    }
    out
}

/// O dano de um quadro dentro do pedaço copiado, já nas coordenadas do pedaço
/// (o canto do pedaço vira 0,0).
pub fn clip_damage(
    damage: &[Rectangle<i32, Physical>],
    region: Rectangle<i32, Physical>,
) -> Vec<Rectangle<i32, Physical>> {
    let mut out = Vec::new();
    for rect in damage {
        if let Some(inside) = rect.intersection(region) {
            out.push(Rectangle::new(
                (inside.loc.x - region.loc.x, inside.loc.y - region.loc.y).into(),
                inside.size,
            ));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: i32, y: i32, w: i32, h: i32) -> Rectangle<i32, Physical> {
        Rectangle::new((x, y).into(), (w, h).into())
    }

    #[test]
    fn regiao_em_pixels_fisicos() {
        // Escala 1: igual ao pedido.
        assert_eq!(
            physical_region(100, 100, 200, 150, (1920, 1080), 1.0),
            Some(rect(100, 100, 200, 150))
        );
        // Escala 1.25: as bordas multiplicadas e arredondadas.
        assert_eq!(
            physical_region(0, 0, 1536, 864, (1920, 1080), 1.25),
            Some(rect(0, 0, 1920, 1080))
        );
        assert_eq!(
            physical_region(1, 1, 3, 3, (1920, 1080), 1.25),
            Some(rect(1, 1, 4, 4))
        );
    }

    #[test]
    fn regiao_cortada_no_monitor() {
        assert_eq!(
            physical_region(1800, -50, 400, 100, (1920, 1080), 1.0),
            Some(rect(1800, 0, 120, 50))
        );
        // Toda fora, ou vazia: nada.
        assert_eq!(physical_region(2000, 0, 10, 10, (1920, 1080), 1.0), None);
        assert_eq!(physical_region(0, 0, 0, 10, (1920, 1080), 1.0), None);
    }

    #[test]
    fn buffer_tem_que_ser_o_anunciado() {
        let spec = BufferSpec::for_region(rect(0, 0, 200, 150));
        assert_eq!(
            spec,
            BufferSpec {
                width: 200,
                height: 150,
                stride: 800
            }
        );
        assert!(buffer_ok(spec, spec, true));
        assert!(!buffer_ok(spec, spec, false));
        let small = BufferSpec { width: 100, ..spec };
        assert!(!buffer_ok(spec, small, true));
    }

    #[test]
    fn motivos_para_recusar() {
        let ok = CopyCheck {
            buffer_ok: true,
            output_present: true,
            capture_enabled: true,
            locked: false,
        };
        assert_eq!(refuse_reason(ok), None);
        assert!(
            refuse_reason(CopyCheck {
                buffer_ok: false,
                ..ok
            })
            .is_some()
        );
        assert!(
            refuse_reason(CopyCheck {
                output_present: false,
                ..ok
            })
            .is_some()
        );
        assert!(
            refuse_reason(CopyCheck {
                capture_enabled: false,
                ..ok
            })
            .is_some()
        );
        assert!(refuse_reason(CopyCheck { locked: true, ..ok }).is_some());
    }

    #[test]
    fn quando_o_pedido_com_dano_espera() {
        // Tela parada e o app já viu: espera.
        assert!(should_wait(true, true, true));
        // Primeiro pedido do app: sai na hora.
        assert!(!should_wait(true, true, false));
        // A tela mudou: sai.
        assert!(!should_wait(true, false, true));
        // `copy` comum nunca espera.
        assert!(!should_wait(false, true, true));
    }

    #[test]
    fn recortar_imagem() {
        // Imagem 3×2: cada pixel guarda o próprio número no vermelho.
        let mut rgba = Vec::new();
        for n in 0..6u8 {
            rgba.extend_from_slice(&[n, 0, 0, 255]);
        }
        let piece = crop_rgba(&rgba, 3, rect(1, 0, 2, 2));
        let reds: Vec<u8> = piece.chunks(4).map(|px| px[0]).collect();
        assert_eq!(reds, vec![1, 2, 4, 5]);
    }

    #[test]
    fn dano_dentro_do_pedaco() {
        let damage = [rect(0, 0, 50, 50), rect(500, 500, 10, 10)];
        let clipped = clip_damage(&damage, rect(40, 40, 100, 100));
        assert_eq!(clipped, vec![rect(0, 0, 10, 10)]);
    }
}
