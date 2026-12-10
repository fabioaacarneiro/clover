//! O desenho da área de trabalho, sem fundo (o papel de parede aparece por baixo):
//! cada ícone com o nome em até 2 linhas, o fundo sólido dos escolhidos, o contorno
//! pontilhado do que tem o foco, o retângulo de seleção (só o contorno) e o campo de
//! renomear. Nada semitransparente (D7): o nome vai em branco, sem sombra.

use clover_config::Color;
use clover_draw::Pixmap;
use clover_draw::file_icons::FileIcon;
use clover_files::kinds;
use clover_files::thumbs::is_picture;
use clover_ui::{Rect, Ui};

use crate::app::Desktop;
use crate::items::{Item, Kind};
use crate::label::label_lines;
use crate::mouse::hit_rect;
use crate::selection::drag_rect;

/// Tamanho do texto dos nomes e altura de cada linha.
const TEXT: f32 = 13.0;
const LINE_H: f32 = 17.0;
/// Espaço entre o topo da célula e o ícone, e entre o ícone e o nome.
const TOP_GAP: f32 = 6.0;
const NAME_GAP: f32 = 4.0;
const WHITE: Color = Color::hex(0xFFFFFF);
/// O nome dos recortados (Ctrl+X).
const DIM: Color = Color::hex(0x9A9A9A);
/// O campo de renomear e o aviso.
const FIELD_BG: Color = Color::hex(0xFFFFFF);
const FIELD_TEXT: Color = Color::hex(0x000000);
const WARNING_BG: Color = Color::hex(0x2B2B2B);
const WARNING_BORDER: Color = Color::hex(0x5A5A5A);

/// Uma cópia mais escura da imagem (o ícone recortado). Só escurece as cores: o que
/// era opaco continua opaco.
fn darker(image: &Pixmap) -> Pixmap {
    let mut out = image.clone();
    for pixel in out.data_mut().chunks_mut(4) {
        for channel in &mut pixel[..3] {
            *channel /= 2;
        }
    }
    out
}

impl Desktop {
    pub fn draw(&mut self, ui: &mut Ui, places: &[(String, Rect)]) {
        let focused = ui.input().focused;
        let main = self.selection.main().map(str::to_string);
        let drop_target = self.drop_target(ui, places);
        for (item, (_, cell)) in self.items.clone().iter().zip(places) {
            let selected = self.selection.contains(&item.key);
            if selected {
                let color = Desktop::selection_color(ui.theme());
                ui.fill(hit_rect(*cell), color);
            }
            if drop_target.as_deref() == Some(item.key.as_str()) {
                let accent = ui.theme().colors.accent;
                ui.stroke(hit_rect(*cell), 1.0, accent);
            }
            if focused && selected && main.as_deref() == Some(item.key.as_str()) {
                dotted_outline(ui, hit_rect(*cell), WHITE);
            }
            self.draw_item(ui, item, *cell);
        }
        self.draw_rubber(ui);
    }

    /// Arrastando arquivos por cima: a pasta (ou o Trash) sob o mouse, que os receberia.
    fn drop_target(&self, ui: &Ui, places: &[(String, Rect)]) -> Option<String> {
        if !ui.input().drag_over {
            return None;
        }
        let pointer = ui.input().pointer?;
        let key = crate::mouse::icon_at(places, pointer)?;
        let dragged = self.drag.as_ref().is_some_and(|d| d.keys.contains(&key));
        let accepts = self.item(&key).is_some_and(Item::accepts_drop);
        (accepts && !dragged).then_some(key)
    }

    /// O ícone e o nome (ou o campo de renomear) de um item.
    fn draw_item(&mut self, ui: &mut Ui, item: &Item, cell: Rect) {
        let size = self.icon_size().icon();
        let icon_x = cell.x + (cell.w - size) / 2.0;
        let icon_y = cell.y + TOP_GAP;
        let is_cut = self.cut.contains(&item.path);
        self.draw_icon(ui, item, icon_x, icon_y, size, is_cut);
        let name_y = icon_y + size + NAME_GAP;
        let renaming = self.rename.as_ref().is_some_and(|r| r.key == item.key);
        if renaming {
            self.draw_rename_field(ui, cell, name_y);
            return;
        }
        let color = if is_cut { DIM } else { WHITE };
        draw_label(ui, &item.label, cell, name_y, color);
    }

    /// A miniatura (fotos) ou o ícone do tema; sem nenhum, o desenhado por código.
    fn draw_icon(&mut self, ui: &mut Ui, item: &Item, x: f32, y: f32, size: f32, is_cut: bool) {
        let px = (size as f64 * ui.scale()).round() as u32;
        let image = self.icon_image(item, px);
        let Some(mut image) = image else {
            let fallback = match item.kind {
                Kind::Folder | Kind::Trash { .. } => FileIcon::Folder,
                _ => FileIcon::File,
            };
            ui.file_icon(fallback, x, y, size);
            return;
        };
        if is_cut {
            image = darker(&image);
        }
        // Miniaturas mantêm a proporção: no meio do quadrado do ícone.
        let scale = ui.scale() as f32;
        let offset_x = (size - image.width() as f32 / scale) / 2.0;
        let offset_y = (size - image.height() as f32 / scale) / 2.0;
        ui.draw_image(&image, x + offset_x, y + offset_y);
    }

    /// A imagem do ícone com `px` pixels (`None` = o tema não tem).
    fn icon_image(&mut self, item: &Item, px: u32) -> Option<Pixmap> {
        let trash_files = self.trash_files();
        match &item.kind {
            Kind::Trash { full } => {
                let names = kinds::folder_icons(&trash_files, &self.home, &trash_files, *full);
                self.icons.get(&names, px).cloned()
            }
            Kind::Folder => {
                let names = kinds::folder_icons(&item.path, &self.home, &trash_files, false);
                self.icons.get(&names, px).cloned()
            }
            Kind::App { icon, .. } => {
                let names = [icon.as_str(), "application-x-executable"];
                self.icons.get(&names, px).cloned()
            }
            Kind::File { executable } => {
                if is_picture(&item.path)
                    && let Some(thumb) = self.thumbs.get(&item.path, px)
                {
                    return Some(thumb.clone());
                }
                let names = kinds::file_icons(&item.key, *executable);
                self.icons.get(&names, px).cloned()
            }
        }
    }

    /// O campo de renomear no lugar do nome: fundo branco, o nome sem a extensão
    /// escolhido até a primeira tecla; embaixo, o aviso (nome repetido).
    fn draw_rename_field(&self, ui: &mut Ui, cell: Rect, name_y: f32) {
        let Some(rename) = &self.rename else {
            return;
        };
        let field = Rect::new(cell.x, name_y - 2.0, cell.w.max(120.0), LINE_H + 4.0);
        ui.fill(field, FIELD_BG);
        ui.stroke(field, 1.0, ui.theme().colors.accent);
        let text_x = field.x + 4.0;
        let (base_w, _) = ui.measure(&rename.base, TEXT);
        if rename.fresh {
            // A parte escolhida: fundo de destaque, letras brancas.
            let accent = ui.theme().colors.accent;
            ui.fill(Rect::new(text_x, field.y + 2.0, base_w, LINE_H), accent);
            ui.draw_text(&rename.base, text_x, name_y, TEXT, WHITE, None);
        } else {
            ui.draw_text(&rename.base, text_x, name_y, TEXT, FIELD_TEXT, None);
            // O cursor de texto depois do que foi digitado (antes da extensão).
            ui.fill(
                Rect::new(text_x + base_w, field.y + 3.0, 1.0, LINE_H - 2.0),
                FIELD_TEXT,
            );
        }
        ui.draw_text(&rename.extension, text_x + base_w, name_y, TEXT, FIELD_TEXT, None);
        if let Some(warning) = &rename.error {
            let (w, _) = ui.measure(warning, TEXT);
            let tip = Rect::new(field.x, field.y + field.h + 4.0, w + 16.0, LINE_H + 10.0);
            ui.fill(tip, WARNING_BG);
            ui.stroke(tip, 1.0, WARNING_BORDER);
            ui.draw_text(warning, tip.x + 8.0, tip.y + 5.0, TEXT, WHITE, None);
        }
    }

    /// O retângulo de seleção: só o contorno de 1 ponto na cor de destaque.
    fn draw_rubber(&self, ui: &mut Ui) {
        let (Some(rubber), Some(pointer)) = (&self.rubber, ui.pointer()) else {
            return;
        };
        let rect = drag_rect(rubber.start, pointer);
        if rect.w < 1.0 && rect.h < 1.0 {
            return;
        }
        let accent = ui.theme().colors.accent;
        ui.stroke(rect, 1.0, accent);
    }
}

/// O nome em até 2 linhas, cada uma no meio da célula; a segunda termina em "…"
/// se não couber.
fn draw_label(ui: &mut Ui, text: &str, cell: Rect, y: f32, color: Color) {
    let max_w = cell.w - 8.0;
    let lines = label_lines(text, max_w, &mut |t: &str| ui.measure(t, TEXT).0);
    for (index, line) in lines.iter().enumerate() {
        let (w, _) = ui.measure(line, TEXT);
        let x = cell.x + 4.0 + ((max_w - w) / 2.0).max(0.0);
        ui.draw_text(line, x, y + index as f32 * LINE_H, TEXT, color, Some(max_w));
    }
}

/// Um contorno pontilhado (1 ponto aceso, 1 apagado), o foco do teclado do Windows.
fn dotted_outline(ui: &mut Ui, r: Rect, color: Color) {
    let mut x = r.x;
    while x < r.x + r.w {
        ui.fill(Rect::new(x, r.y, 1.0, 1.0), color);
        ui.fill(Rect::new(x, r.y + r.h - 1.0, 1.0, 1.0), color);
        x += 2.0;
    }
    let mut y = r.y;
    while y < r.y + r.h {
        ui.fill(Rect::new(r.x, y, 1.0, 1.0), color);
        ui.fill(Rect::new(r.x + r.w - 1.0, y, 1.0, 1.0), color);
        y += 2.0;
    }
}
