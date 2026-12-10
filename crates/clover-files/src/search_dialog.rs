//! A caixa "Search" (Tools → Search..., Ctrl+F, como no Explorer++): onde procurar,
//! o nome (curinga), o atributo e se entra nas subpastas. Os resultados aparecem na
//! própria caixa; o duplo clique abre a pasta do item com ele escolhido. A busca em
//! si fica em `search.rs`.

use std::path::PathBuf;

use clover_ui::{Key, Rect, Ui};

use crate::app::Explorer;
use crate::attributes::Attribute;
use crate::choices::choice_row;
use crate::commands::Action;
use crate::places;
use crate::search::{MAX_RESULTS, SearchQuery, SearchRun};
use crate::style::{DIM_TEXT, HOVER, SELECTED, TEXT, TEXT_COLOR};

const LINE_H: f32 = 24.0;

pub struct SearchDialog {
    folder: String,
    pattern: String,
    attribute: usize,
    subfolders: bool,
    case_sensitive: bool,
    run: Option<SearchRun>,
    results: Vec<PathBuf>,
    /// "12 items found", "Searching…".
    status: String,
    chosen: Option<usize>,
    focused: bool,
}

impl Explorer {
    /// Abre a caixa procurando na pasta mostrada (em This PC, na pasta pessoal).
    pub fn open_search(&mut self) {
        let folder = if self.in_virtual() {
            self.home.clone()
        } else {
            self.location().to_path_buf()
        };
        self.search_dialog = Some(SearchDialog {
            folder: places::address_text(&folder),
            pattern: String::new(),
            attribute: 0,
            subfolders: true,
            case_sensitive: false,
            run: None,
            results: Vec::new(),
            status: String::new(),
            chosen: None,
            focused: false,
        });
    }

    /// Vai para a pasta de um item e o deixa escolhido (resultado da busca).
    pub fn reveal(&mut self, path: PathBuf) {
        let Some(parent) = path.parent() else {
            return;
        };
        self.go(parent.to_path_buf());
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        if self.tab().index_of(&name).is_some() {
            self.tab_mut().selection.set(&name);
            self.reveal_main = true;
        }
    }
}

impl SearchDialog {
    fn start(&mut self, explorer: &Explorer) {
        let attribute = Attribute::ALL[self.attribute];
        let query = SearchQuery {
            folder: places::typed_place(&self.folder, &explorer.home),
            pattern: self.pattern.clone(),
            attribute,
            subfolders: self.subfolders,
            case_sensitive: self.case_sensitive,
            // Os ocultos entram se a janela os mostra, ou se é isso que se procura.
            include_hidden: explorer.show_hidden || attribute == Attribute::Hidden,
        };
        self.results.clear();
        self.chosen = None;
        self.status = "Searching…".into();
        self.run = Some(SearchRun::start(query, explorer.waker.clone()));
    }

    /// A busca acabou? Guarda os resultados. Devolve se chegaram agora.
    pub fn collect(&mut self) -> bool {
        let Some(result) = self.run.as_ref().and_then(SearchRun::finished) else {
            return false;
        };
        self.run = None;
        let count = result.found.len();
        self.status = match (count, result.stopped) {
            (MAX_RESULTS, _) => format!("{MAX_RESULTS} items found (the limit)"),
            (1, false) => "1 item found".into(),
            (n, false) => format!("{n} items found"),
            (n, true) => format!("Stopped: {n} items found"),
        };
        self.results = result.found;
        true
    }
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.search_dialog.take() else {
        return;
    };
    let mut open_item = None;
    let close = ui.dialog("Search", 600.0, 560.0, |ui| {
        ui.label("Search in:");
        ui.text_input("search-folder", &mut dialog.folder, "");
        ui.label("Names (for example *.txt;*.md; empty for any):");
        if !dialog.focused {
            ui.focus_text("search-name");
            dialog.focused = true;
        }
        ui.text_input("search-name", &mut dialog.pattern, "");
        ui.label("Attribute:");
        choice_row(ui, &Attribute::labels(), &mut dialog.attribute);
        ui.checkbox("Search subfolders", &mut dialog.subfolders);
        ui.checkbox("Case sensitive", &mut dialog.case_sensitive);
        ui.row(|ui| {
            let running = dialog.run.is_some();
            if (ui.accent_button("Search").clicked || ui.key_pressed(Key::Enter)) && !running {
                dialog.start(explorer);
            }
            if ui.button("Stop").clicked
                && let Some(run) = &dialog.run
            {
                run.stop();
            }
        });
        ui.label_dim(&dialog.status);
        ui.scroll_area("search-results", 0.0, |ui| {
            for index in 0..dialog.results.len() {
                let resp = result_line(ui, &dialog.results[index], dialog.chosen == Some(index));
                if resp.0 {
                    dialog.chosen = Some(index);
                }
                if resp.1 {
                    open_item = Some(dialog.results[index].clone());
                }
            }
        });
    });
    let finished = open_item.is_some() || close;
    if !finished {
        explorer.search_dialog = Some(dialog);
        return;
    }
    // Fechou com a busca andando: ela para (o resultado não tem mais para onde ir).
    if let Some(run) = &dialog.run {
        run.stop();
    }
    if let Some(path) = open_item {
        explorer.actions.push(Action::Reveal(path));
    }
    ui.clear_focus();
}

/// Uma linha dos resultados: o nome e a pasta (apagada). Devolve (clicada, duplo
/// clique).
fn result_line(ui: &mut Ui, path: &std::path::Path, chosen: bool) -> (bool, bool) {
    let row = ui.allocate_tight(0.0, LINE_H);
    let id = ui.next_id("search-result");
    let resp = ui.interact(id, row);
    if chosen {
        ui.fill(row, SELECTED);
    } else if resp.hovered {
        ui.fill(row, HOVER);
    }
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let folder = path.parent().map(|p| p.display().to_string()).unwrap_or_default();
    let name_box = Rect::new(row.x, row.y, row.w * 0.4, row.h);
    ui.draw_text_in(&name, name_box, row.x + 6.0, TEXT, TEXT_COLOR);
    ui.draw_text_in(&folder, row, row.x + row.w * 0.4 + 8.0, TEXT, DIM_TEXT);
    (resp.clicked, resp.double_clicked)
}
