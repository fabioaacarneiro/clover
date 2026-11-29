//! A caixa de padrão por curinga (`*.txt;*.md`): Selection → Wildcard Select...
//! (escolhe os que casam), Wildcard Deselect... (tira da escolha) e View →
//! Filter... (só os arquivos que casam aparecem na aba).

use clover_ui::{Key, Ui};

use crate::app::Explorer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PatternKind {
    Select,
    Deselect,
    Filter,
}

pub struct PatternDialog {
    pub kind: PatternKind,
    pub pattern: String,
    pub case_sensitive: bool,
}

impl PatternDialog {
    /// A caixa nova (o filtro começa com o da aba, se houver).
    pub fn new(kind: PatternKind, explorer: &Explorer) -> PatternDialog {
        let current = explorer.tab().filter.clone();
        let (pattern, case_sensitive) = match (kind, current) {
            (PatternKind::Filter, Some(filter)) => (filter.pattern, filter.case_sensitive),
            _ => (String::new(), false),
        };
        PatternDialog {
            kind,
            pattern,
            case_sensitive,
        }
    }
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.pattern_dialog.take() else {
        return;
    };
    let title = match dialog.kind {
        PatternKind::Select => "Wildcard Select",
        PatternKind::Deselect => "Wildcard Deselect",
        PatternKind::Filter => "Filter",
    };
    let mut accepted = false;
    let mut cleared = false;
    let close = ui.dialog(title, 440.0, 220.0, |ui| {
        ui.label("Pattern (for example *.txt;*.md):");
        ui.focus_text("pattern");
        ui.text_input("pattern", &mut dialog.pattern, "*.txt");
        ui.checkbox("Case sensitive", &mut dialog.case_sensitive);
        ui.row(|ui| {
            if ui.accent_button("OK").clicked || ui.key_pressed(Key::Enter) {
                accepted = true;
            }
            if dialog.kind == PatternKind::Filter && ui.button("Clear Filter").clicked {
                cleared = true;
            }
        });
    });
    if accepted || cleared {
        let pattern = if cleared {
            String::new()
        } else {
            dialog.pattern.clone()
        };
        explorer.apply_pattern(dialog.kind, &pattern, dialog.case_sensitive);
        ui.clear_focus();
    } else if close {
        ui.clear_focus();
    } else {
        explorer.pattern_dialog = Some(dialog);
    }
}
