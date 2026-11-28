//! As telas This PC e Quick access, como no Explorador do Windows 10:
//!
//! ```text
//!   ⌄ Folders (7) ─────────────────────────────────────────────
//!     📁 Home            📁 Desktop          📁 Documents
//!     📁 Downloads       📁 Music            📁 Pictures
//!   ⌄ Devices and drives (1) ──────────────────────────────────
//!     💽 Local Disk (/)
//!        [██████████░░░░░░]     a barra azul: quanto está usado
//!        214 GB free of 475 GB
//!   ⌄ Network locations (1) ───────────────────────────────────
//! ```
//!
//! Os itens são os mesmos `entries` da lista (escolher, abrir, arrastar funcionam
//! igual); aqui só muda o desenho, em grupos e em blocos. Clicar no título de um grupo
//! fecha ou abre o grupo.

use clover_draw::file_icons::FileIcon;
use clover_ui::{Color, Rect, Ui};

use crate::drives::{Drive, DriveKind, almost_full, free_text, used_fraction};
use crate::view::{LINE, SMALL, draw_chevron_down, draw_chevron_right};
use crate::{Files, kinds, places};

const SECTION_H: f32 = 32.0;
const TILE_W: f32 = 240.0;
const FOLDER_TILE_H: f32 = 56.0;
const DRIVE_TILE_H: f32 = 60.0;
const ICON: f32 = 48.0;
const BAR_W: f32 = 190.0;
const BAR_H: f32 = 14.0;
const SECTION_TEXT: f32 = 15.0;
const NAME_TEXT: f32 = 14.0;

// As cores da barra de espaço do Explorador (chapadas).
const BAR_FILL: Color = Color::hex(0x26A0DA);
const BAR_FULL: Color = Color::hex(0xDA2626);
const BAR_TRACK: Color = Color::hex(0xE6E6E6);
const BAR_BORDER: Color = Color::hex(0xBCBCBC);
const DIM_TEXT: Color = Color::hex(0xA0A0A0);

/// Um grupo da tela: o título e os índices dos itens.
struct Section {
    title: &'static str,
    items: Vec<usize>,
    /// Os blocos dos discos são mais altos (têm a barra).
    drives: bool,
}

impl Files {
    /// A tela inteira. Devolve o item a abrir e se o mouse está sobre algum.
    pub(crate) fn place_page(&mut self, ui: &mut Ui) -> (Option<usize>, bool) {
        let mut open = None;
        let mut hovered = false;
        ui.space(4.0);
        for section in self.sections() {
            if section.items.is_empty() {
                continue;
            }
            let collapsed = self.section_header(ui, section.title, section.items.len());
            if collapsed {
                continue;
            }
            let (index, over) = self.tile_grid(ui, &section);
            open = open.or(index);
            hovered |= over;
        }
        (open, hovered)
    }

    /// Os grupos: no Quick access, só as pastas fixadas; em This PC, as pastas, os
    /// discos e as pastas de rede.
    fn sections(&self) -> Vec<Section> {
        if self.current == places::quick_access() {
            return vec![Section {
                title: "Frequent folders",
                items: (0..self.entries.len()).collect(),
                drives: false,
            }];
        }
        let mut folders = Vec::new();
        let mut disks = Vec::new();
        let mut network = Vec::new();
        for (index, entry) in self.entries.iter().enumerate() {
            match self.drives.at(&entry.path).map(|d| d.kind) {
                None => folders.push(index),
                Some(DriveKind::Local | DriveKind::Removable) => disks.push(index),
                Some(DriveKind::Network) => network.push(index),
            }
        }
        vec![
            Section {
                title: "Folders",
                items: folders,
                drives: false,
            },
            Section {
                title: "Devices and drives",
                items: disks,
                drives: true,
            },
            Section {
                title: "Network locations",
                items: network,
                drives: true,
            },
        ]
    }

    /// O título do grupo (`⌄ Folders (7) ────`). Devolve se o grupo está fechado.
    fn section_header(&mut self, ui: &mut Ui, title: &str, count: usize) -> bool {
        let r = ui.allocate_tight(0.0, SECTION_H);
        let resp = ui.interact(ui.stable_id(&format!("section {title}")), r);
        if resp.clicked {
            match self.collapsed.iter().position(|t| t == title) {
                Some(i) => {
                    self.collapsed.remove(i);
                }
                None => self.collapsed.push(title.to_string()),
            }
        }
        let collapsed = self.collapsed.iter().any(|t| t == title);
        let c = ui.theme().colors.clone();
        let color = if resp.hovered { c.accent } else { c.window_text };
        if collapsed {
            draw_chevron_right(ui, r.x + 12.0, r.y + 12.0, DIM_TEXT);
        } else {
            draw_chevron_down(ui, r.x + 10.0, r.y + 14.0, DIM_TEXT);
        }
        let text = format!("{title} ({count})");
        ui.draw_text_in(&text, r, r.x + 26.0, SECTION_TEXT, color);
        // A linha fina até a ponta direita.
        let (w, _) = ui.measure(&text, SECTION_TEXT);
        let line_x = r.x + 26.0 + w + 10.0;
        ui.fill(
            Rect::new(line_x, r.y + r.h / 2.0, (r.x + r.w - 8.0 - line_x).max(0.0), 1.0),
            LINE,
        );
        collapsed
    }

    /// Os blocos de um grupo, em colunas que enchem a largura.
    fn tile_grid(&mut self, ui: &mut Ui, section: &Section) -> (Option<usize>, bool) {
        let tile_h = if section.drives {
            DRIVE_TILE_H
        } else {
            FOLDER_TILE_H
        };
        let per_row = (((ui.available_width() - 12.0) / TILE_W) as usize).max(1);
        let mut open = None;
        let mut hovered = false;
        for line in section.items.chunks(per_row) {
            let row = ui.allocate_tight(0.0, tile_h + 4.0);
            for (column, &index) in line.iter().enumerate() {
                let x = row.x + 12.0 + column as f32 * TILE_W;
                let tile = Rect::new(x, row.y, TILE_W - 8.0, tile_h);
                let (to_open, over) = self.item_interaction(ui, index, tile);
                open = open.or(to_open);
                hovered |= over;
                let drive = self.drives.at(&self.entries[index].path).cloned();
                match drive {
                    Some(drive) if section.drives => self.drive_tile(ui, tile, &drive),
                    _ => self.folder_tile(ui, index, tile),
                }
            }
        }
        ui.space(4.0);
        (open, hovered)
    }

    /// Uma pasta: o ícone grande e o nome ao lado.
    fn folder_tile(&mut self, ui: &mut Ui, index: usize, r: Rect) {
        let entry = self.entries[index].clone();
        self.entry_icon(ui, &entry, r.x + 4.0, r.y + 4.0, ICON);
        let color = ui.theme().colors.window_text;
        let text_x = r.x + ICON + 12.0;
        ui.draw_text(
            &entry.name,
            text_x,
            r.y + 8.0,
            NAME_TEXT,
            color,
            Some(r.x + r.w - text_x - 4.0),
        );
    }

    /// Um disco: o ícone, o nome, a barra de espaço e "X free of Y".
    fn drive_tile(&mut self, ui: &mut Ui, r: Rect, drive: &Drive) {
        let icons = kinds::drive_icons(drive.kind, &drive.path);
        self.draw_icon(ui, &icons, Some(FileIcon::Folder), r.x + 4.0, r.y + 6.0, ICON);
        let color = ui.theme().colors.window_text;
        let text_x = r.x + ICON + 12.0;
        let text_w = r.x + r.w - text_x - 4.0;
        ui.draw_text(&drive.name, text_x, r.y + 3.0, NAME_TEXT, color, Some(text_w));
        let bar = Rect::new(text_x, r.y + 23.0, BAR_W.min(text_w), BAR_H);
        ui.fill(bar, BAR_BORDER);
        let inside = Rect::new(bar.x + 1.0, bar.y + 1.0, bar.w - 2.0, bar.h - 2.0);
        ui.fill(inside, BAR_TRACK);
        let used = used_fraction(drive.free, drive.total);
        let fill = if almost_full(drive.free, drive.total) {
            BAR_FULL
        } else {
            BAR_FILL
        };
        ui.fill(Rect::new(inside.x, inside.y, inside.w * used, inside.h), fill);
        let text = free_text(drive.free, drive.total);
        ui.draw_text(&text, text_x, r.y + 40.0, SMALL, DIM_TEXT, Some(text_w));
    }
}
