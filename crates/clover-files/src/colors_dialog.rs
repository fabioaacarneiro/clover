//! A caixa "Customize Colors" (Tools → Customize Colors..., como no Explorer++): a
//! lista das regras de cor (a de cima vence), com o padrão, o atributo e a cor da
//! escolhida para editar. O OK grava a lista em `files.color_rules` no
//! `settings.lua`.

use clover_config::settings::SettingValue;
use clover_ui::{Color, Rect, Ui};

use crate::app::Explorer;
use crate::attributes::Attribute;
use crate::bookmarks::neighbor;
use crate::choices::choice_row;
use crate::color_rules::{ColorRule, color_text, parse_color, rule_text};
use crate::style::{DIM_TEXT, HOVER, SELECTED, TEXT};

const LINE_H: f32 = 26.0;
const LIST_H: f32 = 120.0;

pub struct ColorsDialog {
    rules: Vec<ColorRule>,
    chosen: usize,
    /// Os campos da regra escolhida (o que for digitado já vale na lista).
    pattern: String,
    attribute: usize,
    color: String,
}

impl ColorsDialog {
    fn new(rules: Vec<ColorRule>) -> ColorsDialog {
        let mut dialog = ColorsDialog {
            rules,
            chosen: 0,
            pattern: String::new(),
            attribute: 0,
            color: String::new(),
        };
        dialog.fill_fields();
        dialog
    }

    /// Os campos passam a mostrar a regra escolhida.
    fn fill_fields(&mut self) {
        let Some(rule) = self.rules.get(self.chosen) else {
            return;
        };
        self.pattern = rule.pattern.clone();
        self.attribute = rule.attribute.index();
        self.color = color_text(rule.color);
    }

    /// Uma regra nova no fim, já escolhida.
    fn add(&mut self) {
        self.rules.push(ColorRule {
            pattern: "*.txt".into(),
            attribute: Attribute::Any,
            color: 0x4FC3F7,
        });
        self.chosen = self.rules.len() - 1;
        self.fill_fields();
    }

    fn delete(&mut self) {
        if self.chosen >= self.rules.len() {
            return;
        }
        self.rules.remove(self.chosen);
        self.chosen = self.chosen.min(self.rules.len().saturating_sub(1));
        self.fill_fields();
    }

    fn move_chosen(&mut self, up: bool) {
        if self.rules.is_empty() {
            return;
        }
        let target = neighbor(self.chosen, self.rules.len(), up);
        self.rules.swap(self.chosen, target);
        self.chosen = target;
    }
}

impl Explorer {
    pub fn open_colors_dialog(&mut self) {
        self.colors_dialog = Some(ColorsDialog::new(self.color_rules.clone()));
    }

    /// O OK: as regras valem já e vão para o `settings.lua`.
    fn save_color_rules(&mut self, rules: Vec<ColorRule>) {
        let texts: Vec<String> = rules.iter().map(rule_text).collect();
        self.color_rules = rules;
        if !self.save_setting("files.color_rules", SettingValue::List(texts)) {
            self.message = Some("Color rules are set in config.lua (not saved)".into());
        }
    }
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.colors_dialog.take() else {
        return;
    };
    let mut done = false;
    let mut cancelled = false;
    let close = ui.dialog("Customize Colors", 520.0, 500.0, |ui| {
        if dialog.rules.is_empty() {
            ui.label_dim("No color rules. Click New to add one.");
        }
        ui.scroll_area("color-rules", LIST_H, |ui| {
            for index in 0..dialog.rules.len() {
                if rule_line(ui, &dialog.rules[index], index == dialog.chosen) {
                    dialog.chosen = index;
                    dialog.fill_fields();
                }
            }
        });
        ui.row(|ui| {
            if ui.button("New").clicked {
                dialog.add();
            }
            if ui.button("Move Up").clicked {
                dialog.move_chosen(true);
            }
            if ui.button("Move Down").clicked {
                dialog.move_chosen(false);
            }
            if ui.button("Delete").clicked {
                dialog.delete();
            }
        });
        ui.space(6.0);
        fields(ui, &mut dialog);
        ui.row(|ui| {
            if ui.accent_button("OK").clicked {
                done = true;
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if done {
        explorer.save_color_rules(dialog.rules);
    } else if !(cancelled || close) {
        explorer.colors_dialog = Some(dialog);
        return;
    }
    ui.clear_focus();
}

/// Os campos da regra escolhida: mudar já muda a regra (a cor só quando estiver
/// completa, `#RRGGBB`).
fn fields(ui: &mut Ui, dialog: &mut ColorsDialog) {
    if dialog.chosen >= dialog.rules.len() {
        return;
    }
    ui.label("Names (for example *.rs;*.toml; empty for any):");
    if ui.text_input("color-pattern", &mut dialog.pattern, "").changed {
        dialog.rules[dialog.chosen].pattern = dialog.pattern.clone();
    }
    ui.label("Attribute:");
    if choice_row(ui, &Attribute::labels(), &mut dialog.attribute) {
        dialog.rules[dialog.chosen].attribute = Attribute::ALL[dialog.attribute];
    }
    ui.label("Color (#RRGGBB):");
    if ui.text_input("color-value", &mut dialog.color, "#4FC3F7").changed
        && let Some(color) = parse_color(&dialog.color)
    {
        dialog.rules[dialog.chosen].color = color;
    }
}

/// Uma linha da lista: o quadrado da cor e a regra escrita nela. Devolve se foi
/// escolhida.
fn rule_line(ui: &mut Ui, rule: &ColorRule, chosen: bool) -> bool {
    let row = ui.allocate_tight(0.0, LINE_H);
    let id = ui.next_id("color-rule");
    let resp = ui.interact(id, row);
    if chosen {
        ui.fill(row, SELECTED);
    } else if resp.hovered {
        ui.fill(row, HOVER);
    }
    let color = Color::hex(rule.color);
    let swatch = Rect::new(row.x + 8.0, row.y + 6.0, 14.0, 14.0);
    ui.fill(swatch, color);
    ui.stroke(swatch, 1.0, DIM_TEXT);
    ui.draw_text_in(&rule_text(rule), row, row.x + 32.0, TEXT, color);
    resp.clicked
}
