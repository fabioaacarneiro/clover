//! Regras dos monitores, sem nada de hardware (para ler e testar fácil):
//! qual resolução usar, onde cada monitor fica e como manter o mouse nas telas.
//!
//! O backend DRM (`backend/drm.rs`) usa estas funções com os dados da placa.

use smithay::utils::{Logical, Point, Rectangle};

/// Uma resolução que o monitor aceita.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModeInfo {
    pub width: i32,
    pub height: i32,
    /// Em mHz (60 Hz = 60000), como no DRM.
    pub refresh_mhz: i32,
    /// O monitor diz que esta é a melhor.
    pub preferred: bool,
}

/// Lê `"1920x1080"` ou `"1920x1080@60"` (do `config.lua`).
pub fn parse_mode(text: &str) -> Option<(i32, i32, Option<i32>)> {
    let (size, refresh) = match text.split_once('@') {
        Some((size, hz)) => (size, Some(hz.trim().parse::<f64>().ok()?.round() as i32)),
        None => (text, None),
    };
    let (w, h) = size.trim().split_once('x')?;
    Some((w.trim().parse().ok()?, h.trim().parse().ok()?, refresh))
}

/// Índice da resolução a usar: a pedida no config (se existir), senão a preferida do
/// monitor, senão a primeira da lista.
pub fn choose_mode(modes: &[ModeInfo], wanted: &str) -> Option<usize> {
    if modes.is_empty() {
        return None;
    }
    if let Some((w, h, hz)) = parse_mode(wanted) {
        let mut best: Option<usize> = None;
        for (i, m) in modes.iter().enumerate() {
            if m.width != w || m.height != h {
                continue;
            }
            let hz_matches = match hz {
                Some(hz) => (m.refresh_mhz as f64 / 1000.0).round() as i32 == hz,
                None => true,
            };
            if !hz_matches {
                continue;
            }
            // Entre as iguais, a de maior frequência.
            if best.is_none_or(|b| m.refresh_mhz > modes[b].refresh_mhz) {
                best = Some(i);
            }
        }
        if best.is_some() {
            return best;
        }
        tracing::warn!("mode '{wanted}' not available; using the preferred one");
    }
    let preferred = modes.iter().position(|m| m.preferred);
    Some(preferred.unwrap_or(0))
}

/// Onde fica cada monitor na área de trabalho. Os que têm `position` no config ficam
/// lá; os outros vão um ao lado do outro, da esquerda para a direita, depois dos que
/// já estão no lugar. `sizes` em pontos lógicos (resolução ÷ escala).
pub fn place_outputs(sizes: &[(i32, i32)], fixed: &[Option<[i32; 2]>]) -> Vec<(i32, i32)> {
    let mut right_edge = 0;
    for (size, pos) in sizes.iter().zip(fixed) {
        if let Some([x, _]) = pos {
            right_edge = right_edge.max(x + size.0);
        }
    }
    let mut out = Vec::new();
    for (size, pos) in sizes.iter().zip(fixed) {
        match pos {
            Some([x, y]) => out.push((*x, *y)),
            None => {
                out.push((right_edge, 0));
                right_edge += size.0;
            }
        }
    }
    out
}

/// O ponto mais perto de `p` que está dentro de algum monitor (o mouse não sai das
/// telas). Sem monitores, devolve `p`.
pub fn clamp_to_outputs(p: Point<f64, Logical>, outputs: &[Rectangle<i32, Logical>]) -> Point<f64, Logical> {
    let mut best: Option<(f64, Point<f64, Logical>)> = None;
    for r in outputs {
        let max_x = (r.loc.x + r.size.w) as f64 - 1.0;
        let max_y = (r.loc.y + r.size.h) as f64 - 1.0;
        let x = p.x.clamp(r.loc.x as f64, max_x);
        let y = p.y.clamp(r.loc.y as f64, max_y);
        let distance = (x - p.x).powi(2) + (y - p.y).powi(2);
        if best.is_none_or(|(d, _)| distance < d) {
            best = Some((distance, Point::from((x, y))));
        }
    }
    best.map_or(p, |(_, point)| point)
}

impl crate::state::Clover {
    /// Escreve os monitores para a página "Display" das Configurações
    /// (ver `clover_config::outputs_info`).
    pub fn write_outputs_info(&self) {
        use clover_config::outputs_info::{OutputInfo, path_for, to_text};
        let Some(path) = path_for(&self.socket_name.to_string_lossy()) else {
            return;
        };
        let mode_text = |m: smithay::output::Mode| {
            format!(
                "{}x{}@{}",
                m.size.w,
                m.size.h,
                (m.refresh as f64 / 1000.0).round()
            )
        };
        let mut infos = Vec::new();
        for output in self.space.outputs() {
            let Some(current) = output.current_mode() else {
                continue;
            };
            let location = output.current_location();
            // Sem repetir (o mesmo tamanho em frequências quase iguais aparece uma vez).
            let mut modes: Vec<String> = Vec::new();
            for m in output.modes() {
                let text = mode_text(m);
                if !modes.contains(&text) {
                    modes.push(text);
                }
            }
            infos.push(OutputInfo {
                name: output.name(),
                mode: mode_text(current),
                scale: output.current_scale().fractional_scale(),
                position: (location.x, location.y),
                modes,
            });
        }
        if let Err(e) = std::fs::write(&path, to_text(&infos)) {
            tracing::warn!("{}: {e}", path.display());
        }
    }
}

/// O monitor que mostra a maior parte de `rect` (o índice em `outputs`). `None` se
/// `rect` não toca nenhum. Decide a escala que a janela deve usar (escala fracionária).
pub fn main_output(rect: Rectangle<i32, Logical>, outputs: &[Rectangle<i32, Logical>]) -> Option<usize> {
    let mut best: Option<(usize, i64)> = None;
    for (index, output) in outputs.iter().enumerate() {
        let Some(common) = rect.intersection(*output) else {
            continue;
        };
        let area = common.size.w as i64 * common.size.h as i64;
        let bigger = best.is_none_or(|(_, best_area)| area > best_area);
        if area > 0 && bigger {
            best = Some((index, area));
        }
    }
    best.map(|(index, _)| index)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(w: i32, h: i32, hz: i32, preferred: bool) -> ModeInfo {
        ModeInfo {
            width: w,
            height: h,
            refresh_mhz: hz * 1000,
            preferred,
        }
    }

    #[test]
    fn parse() {
        assert_eq!(parse_mode("1920x1080"), Some((1920, 1080, None)));
        assert_eq!(parse_mode("2560x1440@144"), Some((2560, 1440, Some(144))));
        assert_eq!(parse_mode("1920x1080@59.94"), Some((1920, 1080, Some(60))));
        assert_eq!(parse_mode(""), None);
        assert_eq!(parse_mode("big"), None);
    }

    #[test]
    fn choose() {
        let modes = [
            mode(1920, 1080, 60, true),
            mode(1920, 1080, 144, false),
            mode(1280, 720, 60, false),
        ];
        assert_eq!(choose_mode(&modes, ""), Some(0));
        assert_eq!(choose_mode(&modes, "1920x1080"), Some(1)); // a de maior frequência
        assert_eq!(choose_mode(&modes, "1920x1080@60"), Some(0));
        assert_eq!(choose_mode(&modes, "1280x720"), Some(2));
        assert_eq!(choose_mode(&modes, "800x600"), Some(0)); // não existe: a preferida
        assert_eq!(choose_mode(&[], ""), None);
        let no_preferred = [mode(1024, 768, 60, false)];
        assert_eq!(choose_mode(&no_preferred, ""), Some(0));
    }

    #[test]
    fn placement() {
        // Dois monitores sem posição: lado a lado.
        assert_eq!(
            place_outputs(&[(1920, 1080), (1280, 1024)], &[None, None]),
            vec![(0, 0), (1920, 0)]
        );
        // Um com posição fixa: o outro vai depois dele.
        assert_eq!(
            place_outputs(&[(1920, 1080), (1366, 768)], &[Some([0, 0]), None]),
            vec![(0, 0), (1920, 0)]
        );
        assert_eq!(
            place_outputs(&[(1366, 768), (1920, 1080)], &[None, Some([0, -1080])]),
            vec![(1920, 0), (0, -1080)]
        );
    }

    #[test]
    fn clamp() {
        let a = Rectangle::new((0, 0).into(), (1920, 1080).into());
        let b = Rectangle::new((1920, 0).into(), (1280, 720).into());
        let p = |x: f64, y: f64| Point::<f64, Logical>::from((x, y));
        assert_eq!(clamp_to_outputs(p(100.0, 100.0), &[a, b]), p(100.0, 100.0));
        assert_eq!(clamp_to_outputs(p(-50.0, 500.0), &[a, b]), p(0.0, 500.0));
        // Abaixo do segundo monitor (mais baixo): vai para a borda dele.
        assert_eq!(clamp_to_outputs(p(2500.0, 900.0), &[a, b]), p(2500.0, 719.0));
        assert_eq!(clamp_to_outputs(p(5.0, 5.0), &[]), p(5.0, 5.0));
    }

    #[test]
    fn monitor_com_mais_area() {
        let left = Rectangle::new((0, 0).into(), (1920, 1080).into());
        let right = Rectangle::new((1920, 0).into(), (1920, 1080).into());
        let outputs = [left, right];
        // Mais para a direita: o monitor da direita.
        let window = Rectangle::new((1800, 100).into(), (400, 300).into());
        assert_eq!(main_output(window, &outputs), Some(1));
        // Toda na esquerda.
        let window = Rectangle::new((100, 100).into(), (400, 300).into());
        assert_eq!(main_output(window, &outputs), Some(0));
        // Fora de todos.
        let window = Rectangle::new((5000, 0).into(), (10, 10).into());
        assert_eq!(main_output(window, &outputs), None);
    }
}
