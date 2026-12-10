//! Ícones dos indicadores do painel (rede, Wi-Fi, Bluetooth, volume, bateria, a
//! seta dos ícones escondidos, a Central de Ações) e dos botões rápidos, desenhados
//! por código no formato dos do Windows 10 (traços brancos finos; nada copiado, D8).

use tiny_skia::{FillRule, LineCap, Paint, PathBuilder, Pixmap, Stroke, Transform};

use crate::{Color, sk};

/// Que indicador desenhar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Indicator {
    /// Wi-Fi com `bars` arcos acesos (0–4).
    Wifi {
        bars: u8,
    },
    Ethernet,
    /// Sem rede.
    Offline,
    Bluetooth {
        on: bool,
    },
    /// Volume em 0–100 e mudo.
    Volume {
        percent: u8,
        muted: bool,
    },
    Battery {
        percent: u8,
        plugged: bool,
    },
    /// Modo avião ligado (no lugar do ícone de rede).
    Airplane,
    /// A seta "^" que abre os ícones escondidos da bandeja.
    TrayArrow,
    /// A Central de Ações: o balão vazado, ou cheio com notificação nova.
    Notifications {
        unread: bool,
    },
    /// Focus assist (uma lua).
    FocusAssist,
    /// Modo tiling (quatro quadrados).
    Tiling,
    /// Todas as configurações (uma engrenagem).
    Settings,
    /// Brilho da tela (um sol: o círculo e oito raios), no aviso das teclas de brilho.
    Brightness,
}

/// Quantos arcos do Wi-Fi acender (1–4) para um sinal de 0–100.
pub fn wifi_bars(signal: u8) -> u8 {
    1 + (signal / 25).min(3)
}

const WHITE: Color = Color::hex(0xFFFFFF);
const DIM: Color = Color::hex(0x5A5A5A);
const RED: Color = Color::hex(0xE81123);

fn stroke(pm: &mut Pixmap, pb: PathBuilder, color: Color, width: f32) {
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(sk(color));
    let st = Stroke {
        width,
        line_cap: LineCap::Round,
        ..Stroke::default()
    };
    pm.stroke_path(&path, &paint, &st, Transform::identity(), None);
}

fn fill(pm: &mut Pixmap, pb: PathBuilder, color: Color) {
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint {
        anti_alias: true,
        ..Paint::default()
    };
    paint.set_color(sk(color));
    pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
}

/// Um arco de circunferência (ângulos em radianos), como uma série de retas.
fn arc(pb: &mut PathBuilder, cx: f32, cy: f32, r: f32, from: f32, to: f32) {
    let steps = 16;
    for i in 0..=steps {
        let a = from + (to - from) * i as f32 / steps as f32;
        let (x, y) = (cx + r * a.cos(), cy + r * a.sin());
        if i == 0 {
            pb.move_to(x, y)
        } else {
            pb.line_to(x, y)
        }
    }
}

/// Desenha o indicador centrado em `(cx, cy)`, num quadrado de ~16 pontos × `s`.
pub fn draw_indicator(pm: &mut Pixmap, indicator: Indicator, cx: f32, cy: f32, s: f32) {
    let w = 1.4 * s;
    match indicator {
        Indicator::Wifi { bars } => {
            // Ponto embaixo e três arcos em leque (para cima).
            let base_y = cy + 6.0 * s;
            let mut dot = PathBuilder::new();
            dot.push_circle(cx, base_y - 1.0 * s, 1.3 * s);
            fill(pm, dot, if bars >= 1 { WHITE } else { DIM });
            for i in 1..=3u8 {
                let mut pb = PathBuilder::new();
                let r = 3.5 * s * i as f32;
                arc(&mut pb, cx, base_y, r, -2.4, -0.74);
                stroke(pm, pb, if bars > i { WHITE } else { DIM }, w);
            }
        }
        Indicator::Ethernet | Indicator::Offline => {
            // Um monitor com o pé (o ícone de rede com cabo do Windows).
            let color = if indicator == Indicator::Offline {
                DIM
            } else {
                WHITE
            };
            let mut pb = PathBuilder::new();
            let (l, t, r, b) = (cx - 7.0 * s, cy - 6.0 * s, cx + 7.0 * s, cy + 3.0 * s);
            pb.move_to(l, t);
            pb.line_to(r, t);
            pb.line_to(r, b);
            pb.line_to(l, b);
            pb.close();
            pb.move_to(cx, b);
            pb.line_to(cx, cy + 6.0 * s);
            pb.move_to(cx - 4.0 * s, cy + 6.0 * s);
            pb.line_to(cx + 4.0 * s, cy + 6.0 * s);
            stroke(pm, pb, color, w);
            if indicator == Indicator::Offline {
                let mut x = PathBuilder::new();
                x.move_to(cx - 3.0 * s, cy - 4.0 * s);
                x.line_to(cx + 3.0 * s, cy + 1.0 * s);
                x.move_to(cx + 3.0 * s, cy - 4.0 * s);
                x.line_to(cx - 3.0 * s, cy + 1.0 * s);
                stroke(pm, x, RED, w);
            }
        }
        Indicator::Bluetooth { on } => {
            // A runa do Bluetooth: traço vertical e os dois "bicos".
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 4.0 * s, cy - 3.5 * s);
            pb.line_to(cx + 3.5 * s, cy + 3.5 * s);
            pb.line_to(cx, cy + 7.0 * s);
            pb.line_to(cx, cy - 7.0 * s);
            pb.line_to(cx + 3.5 * s, cy - 3.5 * s);
            pb.line_to(cx - 4.0 * s, cy + 3.5 * s);
            stroke(pm, pb, if on { WHITE } else { DIM }, w);
        }
        Indicator::Volume { percent, muted } => {
            // Alto-falante: caixinha + cone.
            let mut body = PathBuilder::new();
            body.move_to(cx - 7.0 * s, cy - 2.5 * s);
            body.line_to(cx - 4.0 * s, cy - 2.5 * s);
            body.line_to(cx, cy - 6.5 * s);
            body.line_to(cx, cy + 6.5 * s);
            body.line_to(cx - 4.0 * s, cy + 2.5 * s);
            body.line_to(cx - 7.0 * s, cy + 2.5 * s);
            body.close();
            stroke(pm, body, WHITE, w);
            if muted {
                let mut x = PathBuilder::new();
                x.move_to(cx + 3.0 * s, cy - 3.0 * s);
                x.line_to(cx + 8.0 * s, cy + 3.0 * s);
                x.move_to(cx + 8.0 * s, cy - 3.0 * s);
                x.line_to(cx + 3.0 * s, cy + 3.0 * s);
                stroke(pm, x, WHITE, w);
                return;
            }
            // Ondas: uma a cada terço do volume.
            let waves = match percent {
                0 => 0,
                1..=33 => 1,
                34..=66 => 2,
                _ => 3,
            };
            for i in 1..=waves {
                let mut pb = PathBuilder::new();
                arc(&mut pb, cx, cy, 3.0 * s * i as f32, -0.8, 0.8);
                stroke(pm, pb, WHITE, w);
            }
        }
        Indicator::Battery { percent, plugged } => {
            // Bateria deitada: contorno, polo à direita e o nível cheio por dentro.
            let (l, t, r, b) = (cx - 8.0 * s, cy - 4.5 * s, cx + 6.0 * s, cy + 4.5 * s);
            let mut outline = PathBuilder::new();
            outline.move_to(l, t);
            outline.line_to(r, t);
            outline.line_to(r, b);
            outline.line_to(l, b);
            outline.close();
            outline.move_to(r + 2.0 * s, cy - 2.0 * s);
            outline.line_to(r + 2.0 * s, cy + 2.0 * s);
            stroke(pm, outline, WHITE, w);
            let level = percent.min(100) as f32 / 100.0;
            let inner_w = (r - l - 4.0 * s) * level;
            let mut level_box = PathBuilder::new();
            level_box.move_to(l + 2.0 * s, t + 2.0 * s);
            level_box.line_to(l + 2.0 * s + inner_w, t + 2.0 * s);
            level_box.line_to(l + 2.0 * s + inner_w, b - 2.0 * s);
            level_box.line_to(l + 2.0 * s, b - 2.0 * s);
            level_box.close();
            fill(pm, level_box, if percent < 15 && !plugged { RED } else { WHITE });
            if plugged {
                // Um raio pequeno em cima (carregando / na tomada).
                let mut bolt = PathBuilder::new();
                bolt.move_to(cx + 1.0 * s, cy - 8.0 * s);
                bolt.line_to(cx - 2.0 * s, cy - 5.0 * s);
                bolt.line_to(cx + 1.0 * s, cy - 5.0 * s);
                bolt.line_to(cx - 1.0 * s, cy - 2.0 * s);
                stroke(pm, bolt, Color::hex(0xFFC83D), w);
            }
        }
        Indicator::Airplane => {
            // Avião visto de cima, com o nariz para o alto: corpo, asas e cauda.
            let mut pb = PathBuilder::new();
            pb.move_to(cx, cy - 8.0 * s);
            pb.line_to(cx, cy + 7.0 * s);
            pb.move_to(cx - 8.0 * s, cy + 1.5 * s);
            pb.line_to(cx, cy - 3.0 * s);
            pb.line_to(cx + 8.0 * s, cy + 1.5 * s);
            pb.move_to(cx - 3.5 * s, cy + 7.5 * s);
            pb.line_to(cx, cy + 5.0 * s);
            pb.line_to(cx + 3.5 * s, cy + 7.5 * s);
            stroke(pm, pb, WHITE, w);
        }
        Indicator::TrayArrow => {
            let mut pb = PathBuilder::new();
            pb.move_to(cx - 4.0 * s, cy + 2.0 * s);
            pb.line_to(cx, cy - 2.0 * s);
            pb.line_to(cx + 4.0 * s, cy + 2.0 * s);
            stroke(pm, pb, WHITE, w);
        }
        Indicator::Notifications { unread } => {
            // Balão de fala com a ponta embaixo, à direita. As medidas caem no meio do
            // pixel (os ".5") para o traço fino ficar nítido, sem borrar em duas linhas.
            let (l, t, r, b) = (cx - 7.5 * s, cy - 6.5 * s, cx + 7.5 * s, cy + 3.5 * s);
            let mut pb = PathBuilder::new();
            pb.move_to(l, t);
            pb.line_to(r, t);
            pb.line_to(r, b);
            pb.line_to(cx + 4.0 * s, b);
            pb.line_to(cx + 4.0 * s, cy + 7.5 * s);
            pb.line_to(cx, b);
            pb.line_to(l, b);
            pb.close();
            if unread {
                fill(pm, pb, WHITE);
            } else {
                stroke(pm, pb, WHITE, w);
                // Três linhas de "texto" dentro do balão vazado.
                let mut lines = PathBuilder::new();
                for dy in [-3.5, -1.5, 0.5] {
                    lines.move_to(cx - 4.0 * s, cy + dy * s);
                    lines.line_to(cx + 4.0 * s, cy + dy * s);
                }
                stroke(pm, lines, WHITE, w * 0.7);
            }
        }
        Indicator::FocusAssist => {
            // Lua crescente: a borda de fora de um círculo (raio 7) e, de volta, a de um
            // círculo menor (raio 5,5) deslocado para cima e para a direita, que "morde"
            // o primeiro. Os ângulos são os dos dois pontos onde os círculos se cruzam.
            let (bite_x, bite_y) = (cx + 3.5 * s, cy - 2.5 * s);
            let mut pb = PathBuilder::new();
            arc(&mut pb, cx, cy, 7.0 * s, 0.2836, 4.7591);
            let steps = 16;
            for i in 0..=steps {
                let angle = 4.0974 + (0.9453 - 4.0974) * i as f32 / steps as f32;
                pb.line_to(bite_x + 5.5 * s * angle.cos(), bite_y + 5.5 * s * angle.sin());
            }
            pb.close();
            stroke(pm, pb, WHITE, w);
        }
        Indicator::Brightness => {
            let mut sun = PathBuilder::new();
            sun.push_circle(cx, cy, 3.5 * s);
            stroke(pm, sun, WHITE, w);
            let mut rays = PathBuilder::new();
            for i in 0..8 {
                let angle = i as f32 * std::f32::consts::FRAC_PI_4;
                let (dx, dy) = (angle.cos(), angle.sin());
                rays.move_to(cx + 5.5 * s * dx, cy + 5.5 * s * dy);
                rays.line_to(cx + 7.5 * s * dx, cy + 7.5 * s * dy);
            }
            stroke(pm, rays, WHITE, w);
        }
        Indicator::Tiling => {
            let mut pb = PathBuilder::new();
            for (x, y) in [(-7.0, -7.0), (1.0, -7.0), (-7.0, 1.0), (1.0, 1.0)] {
                let (l, t) = (cx + x * s, cy + y * s);
                pb.move_to(l, t);
                pb.line_to(l + 6.0 * s, t);
                pb.line_to(l + 6.0 * s, t + 6.0 * s);
                pb.line_to(l, t + 6.0 * s);
                pb.close();
            }
            stroke(pm, pb, WHITE, w);
        }
        Indicator::Settings => {
            // Engrenagem: o anel e oito dentes.
            let mut ring = PathBuilder::new();
            ring.push_circle(cx, cy, 4.5 * s);
            stroke(pm, ring, WHITE, w * 1.4);
            let mut teeth = PathBuilder::new();
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::FRAC_PI_4;
                teeth.move_to(cx + 5.0 * s * a.cos(), cy + 5.0 * s * a.sin());
                teeth.line_to(cx + 7.5 * s * a.cos(), cy + 7.5 * s * a.sin());
            }
            stroke(pm, teeth, WHITE, w * 1.6);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixel;

    fn white_count(pm: &Pixmap) -> usize {
        pm.pixels()
            .iter()
            .filter(|p| p.red() > 200 && p.blue() > 200)
            .count()
    }

    #[test]
    fn wifi_bars_follow_the_signal() {
        assert_eq!(wifi_bars(0), 1);
        assert_eq!(wifi_bars(50), 3);
        assert_eq!(wifi_bars(100), 4);
    }

    #[test]
    fn new_icons_are_drawn() {
        let icons = [
            Indicator::Airplane,
            Indicator::TrayArrow,
            Indicator::FocusAssist,
            Indicator::Tiling,
            Indicator::Settings,
        ];
        for icon in icons {
            let mut pm = Pixmap::new(24, 24).unwrap();
            draw_indicator(&mut pm, icon, 12.0, 12.0, 1.0);
            assert!(white_count(&pm) > 5, "{icon:?}");
        }
        // Com notificação nova, o balão fica cheio (mais branco).
        let mut empty = Pixmap::new(24, 24).unwrap();
        draw_indicator(
            &mut empty,
            Indicator::Notifications { unread: false },
            12.0,
            12.0,
            1.0,
        );
        let mut full = Pixmap::new(24, 24).unwrap();
        draw_indicator(
            &mut full,
            Indicator::Notifications { unread: true },
            12.0,
            12.0,
            1.0,
        );
        assert!(white_count(&full) > white_count(&empty) + 20);
    }

    #[test]
    fn levels_change_the_drawing() {
        let mut weak = Pixmap::new(24, 24).unwrap();
        draw_indicator(&mut weak, Indicator::Wifi { bars: 1 }, 12.0, 12.0, 1.0);
        let mut strong = Pixmap::new(24, 24).unwrap();
        draw_indicator(&mut strong, Indicator::Wifi { bars: 4 }, 12.0, 12.0, 1.0);
        assert!(white_count(&strong) > white_count(&weak) + 10);

        let mut low = Pixmap::new(24, 24).unwrap();
        draw_indicator(
            &mut low,
            Indicator::Battery {
                percent: 10,
                plugged: false,
            },
            12.0,
            12.0,
            1.0,
        );
        // Pouca bateria: o nível fica vermelho.
        assert!(low.pixels().iter().any(|p| p.red() > 200 && p.green() < 50));
        let mut full = Pixmap::new(24, 24).unwrap();
        draw_indicator(
            &mut full,
            Indicator::Battery {
                percent: 100,
                plugged: false,
            },
            12.0,
            12.0,
            1.0,
        );
        assert_eq!(pixel(&full, 10, 12).map(|c| c.r), Some(255));
    }
}
