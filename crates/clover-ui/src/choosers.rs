//! Widgets de escolha: abas, menu suspenso e linha de árvore (no visual do Windows 10
//! escuro, flat).
//!
//! O menu suspenso abre a lista logo abaixo dele, empurrando o resto da página (não
//! há janela por cima): no modo imediato, desenhar por cima de widgets que vêm
//! depois exigiria guardar o desenho para o fim do quadro. Assim é mais simples, e a
//! lista tem rolagem quando é comprida.

use clover_draw::Color;

use crate::ui::{Rect, Response, Ui};
use crate::widgets::{ROW, TEXT};

/// Altura máxima da lista aberta de um menu suspenso.
const DROPDOWN_LIST_H: f32 = 240.0;
/// Altura das linhas da lista e da árvore.
const LINE_H: f32 = 28.0;
/// Quanto cada nível da árvore anda para a direita.
const TREE_INDENT: f32 = 16.0;

impl Ui<'_> {
    /// Abas no estilo do Windows 10 ("pivot"): texto, a escolhida mais clara e
    /// sublinhada na cor de destaque. Devolve `true` quando outra aba foi escolhida.
    pub fn tabs(&mut self, labels: &[&str], selected: &mut usize) -> bool {
        let mut changed = false;
        self.row(|ui| {
            for (index, label) in labels.iter().enumerate() {
                let (text_w, _) = ui.measure(label, TEXT);
                let id = ui.next_id(label);
                let r = ui.allocate(text_w + 8.0, ROW + 4.0);
                let resp = ui.interact(id, r);
                let c = ui.theme().colors.clone();
                let chosen = index == *selected;
                let color = if chosen || resp.hovered {
                    c.window_text
                } else {
                    c.text_dim
                };
                ui.draw_text_in(label, r, r.x + 4.0, TEXT, color);
                if chosen {
                    ui.fill(Rect::new(r.x, r.y + r.h - 3.0, r.w, 3.0), c.accent);
                }
                if resp.clicked && !chosen {
                    *selected = index;
                    changed = true;
                }
            }
        });
        changed
    }

    /// Menu suspenso: mostra a opção escolhida; clicar abre a lista. `id_name` tem que
    /// ser único na área. Devolve `true` quando outra opção foi escolhida.
    pub fn dropdown(&mut self, id_name: &str, options: &[String], selected: &mut usize) -> bool {
        let id = self.stable_id(id_name);
        let width = self.available_width().min(360.0);
        let r = self.allocate(width, ROW);
        let resp = self.interact(id, r);
        let open = self.mem.open_dropdown == Some(id);
        let c = self.theme().colors.clone();
        let bg = if resp.hovered || open {
            c.control_hover
        } else {
            c.control
        };
        self.fill(r, bg);
        self.stroke(r, 1.0, c.control_border);
        let current = options.get(*selected).map(String::as_str).unwrap_or("");
        let text_box = Rect::new(r.x, r.y, r.w - 30.0, r.h);
        self.draw_text_in(current, text_box, r.x + 10.0, TEXT, c.window_text);
        draw_chevron_down(self, r.x + r.w - 22.0, r.y + r.h / 2.0 - 2.0, c.window_text);
        if resp.clicked {
            self.mem.open_dropdown = if open { None } else { Some(id) };
            self.mem.repaint = true;
        }
        if !open {
            return false;
        }
        self.dropdown_list(id_name, options, selected, width)
    }

    /// A lista aberta do menu suspenso, embaixo dele.
    fn dropdown_list(&mut self, id_name: &str, options: &[String], selected: &mut usize, width: f32) -> bool {
        let c = self.theme().colors.clone();
        let height = (options.len() as f32 * LINE_H).clamp(LINE_H, DROPDOWN_LIST_H);
        // Colada no botão (sem o espaço comum entre widgets).
        self.cursor.1 -= crate::ui::SPACING;
        let area = self.allocate(width, height + 2.0);
        self.fill(area, c.menu);
        let mut picked = None;
        let inner = Rect::new(area.x + 1.0, area.y + 1.0, area.w - 2.0, area.h - 2.0);
        self.region(inner, |ui| {
            ui.scroll_area(&format!("{id_name} list"), height, |ui| {
                for (index, option) in options.iter().enumerate() {
                    let row = ui.allocate_tight(0.0, LINE_H);
                    let row_id = ui.next_id(option);
                    let row_resp = ui.interact(row_id, row);
                    if index == *selected {
                        ui.fill(row, c.control_hover);
                    } else if row_resp.hovered {
                        ui.fill(row, c.control);
                    }
                    ui.draw_text_in(option, row, row.x + 10.0, TEXT, c.window_text);
                    if row_resp.clicked {
                        picked = Some(index);
                    }
                }
            });
        });
        self.stroke(area, 1.0, c.control_border);
        // Clicar fora (nem no botão nem na lista) fecha.
        let pressed_outside = self.input.pressed && !self.pointer().is_some_and(|p| area.contains(p));
        let on_button = self
            .pointer()
            .is_some_and(|p| Rect::new(area.x, area.y - ROW, area.w, ROW).contains(p));
        if pressed_outside && !on_button {
            self.mem.open_dropdown = None;
            self.mem.repaint = true;
        }
        let Some(index) = picked else {
            return false;
        };
        self.mem.open_dropdown = None;
        self.mem.repaint = true;
        let changed = index != *selected;
        *selected = index;
        changed
    }

    /// Uma linha de árvore (como o painel do Explorador): recuo pelo nível (`depth`),
    /// a setinha que abre e fecha (quando `expanded` é dado; sem ele, a linha é uma
    /// folha) e o fundo da escolhida. Clicar na setinha só abre/fecha; clicar no resto
    /// da linha chega como `clicked` na resposta.
    pub fn tree_node(
        &mut self,
        label: &str,
        depth: usize,
        expanded: Option<&mut bool>,
        selected: bool,
    ) -> Response {
        let id = self.next_id(label);
        let r = self.allocate_tight(0.0, LINE_H);
        let mut resp = self.interact(id, r);
        let c = self.theme().colors.clone();
        if selected {
            self.fill(r, c.control_hover);
        } else if resp.hovered {
            self.fill(r, c.control);
        }
        let x = r.x + 8.0 + depth as f32 * TREE_INDENT;
        if let Some(expanded) = expanded {
            let arrow = Rect::new(x - 4.0, r.y, 16.0, r.h);
            let arrow_id = self.next_id(&format!("{label} arrow"));
            let arrow_resp = self.interact(arrow_id, arrow);
            let color = if arrow_resp.hovered { c.accent } else { c.text_dim };
            if *expanded {
                draw_chevron_down(self, x, r.y + r.h / 2.0 - 2.0, color);
            } else {
                draw_chevron_right(self, x + 2.0, r.y + r.h / 2.0 - 4.0, color);
            }
            if arrow_resp.clicked {
                *expanded = !*expanded;
                self.mem.repaint = true;
                resp.clicked = false;
            }
        }
        self.draw_text_in(label, r, x + 16.0, TEXT, c.window_text);
        resp
    }
}

/// Setinha para baixo (⌄) de 9×5 com a ponta de cima em `(x, y)`.
fn draw_chevron_down(ui: &mut Ui, x: f32, y: f32, color: Color) {
    for i in 0..5 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + i, 1.0, 1.0), color);
        ui.fill(Rect::new(x + 8.0 - i, y + i, 1.0, 1.0), color);
    }
}

/// Setinha para a direita (›) de 5×9 com a ponta de cima em `(x, y)`.
pub(crate) fn draw_chevron_right(ui: &mut Ui, x: f32, y: f32, color: Color) {
    for i in 0..5 {
        let i = i as f32;
        ui.fill(Rect::new(x + i, y + i, 1.0, 1.0), color);
        ui.fill(Rect::new(x + i, y + 8.0 - i, 1.0, 1.0), color);
    }
}

#[cfg(test)]
mod tests {
    use crate::input::Input;
    use crate::ui::Memory;
    use crate::widgets::tests::{at, frame};

    fn fonts() -> Vec<String> {
        ["Sans", "Serif", "Mono"].iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn menu_suspenso_abre_e_escolhe() {
        let mut mem = Memory::default();
        let mut chosen = 0;
        let options = fonts();
        // O botão ocupa y 0..32; clicar abre a lista (linhas de 28 a partir de y 33).
        let draw = |ui: &mut crate::ui::Ui, chosen: &mut usize| ui.dropdown("font", &options, chosen);
        frame(&mut mem, &pressed_at(100.0, 16.0), |ui| draw(ui, &mut chosen));
        frame(&mut mem, &released_at(100.0, 16.0), |ui| draw(ui, &mut chosen));
        assert!(mem.open_dropdown.is_some());
        // Primeiro quadro aberto: a lista mede o conteúdo.
        frame(&mut mem, &at(100.0, 200.0), |ui| draw(ui, &mut chosen));
        // Clica em "Mono" (terceira linha: 33 + 2×28 + 14 = 103).
        frame(&mut mem, &pressed_at(100.0, 103.0), |ui| draw(ui, &mut chosen));
        let (changed, _) = frame(&mut mem, &released_at(100.0, 103.0), |ui| draw(ui, &mut chosen));
        assert!(changed);
        assert_eq!(chosen, 2);
        assert!(mem.open_dropdown.is_none());
    }

    #[test]
    fn abas_trocam() {
        let mut mem = Memory::default();
        let mut selected = 0;
        let labels = ["One", "Two"];
        // "One" tem uns 30 de largura + 8: "Two" começa depois de 38 + 8 de espaço.
        frame(&mut mem, &pressed_at(70.0, 10.0), |ui| {
            ui.tabs(&labels, &mut selected)
        });
        let (changed, _) = frame(&mut mem, &released_at(70.0, 10.0), |ui| {
            ui.tabs(&labels, &mut selected)
        });
        assert!(changed);
        assert_eq!(selected, 1);
    }

    #[test]
    fn arvore_abre_pela_setinha() {
        let mut mem = Memory::default();
        let mut expanded = false;
        // A setinha fica em x 4..20 (nível 0).
        frame(&mut mem, &pressed_at(10.0, 14.0), |ui| {
            ui.tree_node("Folder", 0, Some(&mut expanded), false)
        });
        let (resp, _) = frame(&mut mem, &released_at(10.0, 14.0), |ui| {
            ui.tree_node("Folder", 0, Some(&mut expanded), false)
        });
        assert!(expanded);
        // Clicar na setinha não conta como clicar na linha.
        assert!(!resp.clicked);
    }

    fn pressed_at(x: f32, y: f32) -> Input {
        Input {
            pressed: true,
            button_down: true,
            ..at(x, y)
        }
    }

    fn released_at(x: f32, y: f32) -> Input {
        Input {
            released: true,
            ..at(x, y)
        }
    }
}
