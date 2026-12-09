//! Salvar a listagem da pasta num arquivo de texto (File → Save Folder Listing, como
//! o "Save Directory Listing" do Explorer++): nome, tipo, tamanho e data de cada
//! item, na ordem e com o filtro da aba, e os totais no fim.

use std::path::Path;

use clover_ui::{Key, Ui};

use crate::app::Explorer;
use crate::columns::format_date;
use crate::drives::short_size;
use crate::listing::{Entry, kind_label, unique_name};
use crate::places;

/// O texto da listagem. `saved_at` é a data já escrita (fica fora para o teste não
/// depender do relógio).
pub fn listing_text(folder: &str, entries: &[Entry], saved_at: &str) -> String {
    let headers = ["Name", "Type", "Size", "Date modified"];
    let mut rows = Vec::new();
    for entry in entries {
        let size = if entry.is_dir {
            String::new()
        } else {
            short_size(entry.size)
        };
        let date = entry.modified.map(format_date).unwrap_or_default();
        rows.push([entry.name.clone(), kind_label(entry), size, date]);
    }
    // Cada coluna com a largura do texto mais comprido dela.
    let mut widths = headers.map(|h| h.chars().count());
    for row in &rows {
        for (column, text) in row.iter().enumerate() {
            widths[column] = widths[column].max(text.chars().count());
        }
    }
    let mut out = format!("Folder listing: {folder}\nSaved: {saved_at}\n\n");
    out.push_str(&table_line(&headers.map(String::from), &widths));
    out.push_str(&table_line(&widths.map(|w| "-".repeat(w)), &widths));
    for row in &rows {
        out.push_str(&table_line(row, &widths));
    }
    let folders = entries.iter().filter(|e| e.is_dir).count();
    let files = entries.len() - folders;
    let bytes: u64 = entries.iter().filter(|e| !e.is_dir).map(|e| e.size).sum();
    out.push_str(&format!(
        "\n{}, {}, {}\n",
        count_label(folders, "folder"),
        count_label(files, "file"),
        short_size(bytes)
    ));
    out
}

/// "1 folder", "3 folders".
fn count_label(count: usize, word: &str) -> String {
    if count == 1 {
        format!("1 {word}")
    } else {
        format!("{count} {word}s")
    }
}

/// Uma linha da tabela: as colunas completadas com espaços, sem espaço no fim.
fn table_line(cells: &[String; 4], widths: &[usize; 4]) -> String {
    let mut line = String::new();
    for (column, text) in cells.iter().enumerate() {
        line.push_str(text);
        let pad = widths[column] - text.chars().count();
        line.push_str(&" ".repeat(pad + 2));
    }
    format!("{}\n", line.trim_end())
}

/// A caixa "Save Folder Listing": onde gravar.
pub struct ListingDialog {
    pub path: String,
    pub focused: bool,
}

impl Explorer {
    /// Abre a caixa com um nome livre na pasta mostrada (`Documents listing.txt`).
    pub fn open_listing_dialog(&mut self) {
        if self.in_virtual() {
            return;
        }
        let folder = self.location().to_path_buf();
        let base = format!("{} listing.txt", self.title_of(&folder));
        let name = unique_name(&folder, &base);
        self.listing_dialog = Some(ListingDialog {
            path: folder.join(name).display().to_string(),
            focused: false,
        });
    }

    /// Grava a listagem da aba aberta em `path` (não sobrescreve).
    pub fn save_listing(&mut self, path: &Path) {
        let now = format_date(std::time::SystemTime::now());
        let folder = places::address_text(self.location());
        let text = listing_text(&folder, &self.tab().entries, &now);
        let written = std::fs::File::create_new(path).and_then(|mut file| {
            use std::io::Write;
            file.write_all(text.as_bytes())
        });
        self.message = Some(match written {
            Ok(()) => format!("Saved the listing to {}", path.display()),
            Err(e) => format!("Cannot save {}: {e}", path.display()),
        });
        self.reload();
    }
}

pub fn draw(explorer: &mut Explorer, ui: &mut Ui) {
    let Some(mut dialog) = explorer.listing_dialog.take() else {
        return;
    };
    let mut accepted = false;
    let mut cancelled = false;
    let close = ui.dialog("Save Folder Listing", 520.0, 170.0, |ui| {
        ui.label("Save the listing as:");
        if !dialog.focused {
            ui.focus_text("listing-path");
            dialog.focused = true;
        }
        ui.text_input("listing-path", &mut dialog.path, "");
        ui.row(|ui| {
            if ui.accent_button("Save").clicked || ui.key_pressed(Key::Enter) {
                accepted = true;
            }
            if ui.button("Cancel").clicked {
                cancelled = true;
            }
        });
    });
    if accepted {
        let path = places::typed_place(&dialog.path, &explorer.home);
        explorer.save_listing(&path);
    }
    if accepted || cancelled || close {
        ui.clear_focus();
    } else {
        explorer.listing_dialog = Some(dialog);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listagem_em_colunas() {
        let entries = vec![
            Entry {
                name: "Docs".into(),
                is_dir: true,
                ..Entry::default()
            },
            Entry {
                name: "notes.txt".into(),
                size: 2048,
                ..Entry::default()
            },
        ];
        let text = listing_text("/home/a", &entries, "2026-12-09 10:00");
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines[0], "Folder listing: /home/a");
        assert_eq!(lines[1], "Saved: 2026-12-09 10:00");
        assert!(lines[3].starts_with("Name       Type"), "{text}");
        assert!(lines[4].starts_with("---------  ----"), "{text}");
        assert!(lines[5].starts_with("Docs       File folder"), "{text}");
        assert!(lines[6].starts_with("notes.txt  "), "{text}");
        assert!(lines[6].contains(&short_size(2048)), "{text}");
        assert_eq!(lines[8], format!("1 folder, 1 file, {}", short_size(2048)));
        // Sem espaço sobrando no fim das linhas.
        assert!(text.lines().all(|l| l == l.trim_end()));
    }
}
