//! Os widgets, no visual do Windows 10 escuro (flat, sem degradê nem sombra).
//! Cada um é um método de `Ui`: desenha e já responde ao mouse/teclado.

use clover_draw::{Color, Pixmap};

use crate::field_edit::FieldCursor;
use crate::ui::{Id, Rect, Response, SPACING, Ui};

/// Tamanhos de texto (pontos).
pub const TEXT: f32 = 14.0;
pub const HEADING: f32 = 28.0;
pub const SUBHEADING: f32 = 18.0;
/// Altura padrão de uma linha de controle.
pub const ROW: f32 = 32.0;

/// O jeito de um campo de texto.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Field {
    Text,
    /// Sem fundo nem borda (o app desenha a moldura).
    Frameless,
    /// Senha: `•` no lugar das letras.
    Secret,
}

impl Ui<'_> {
    // ---------------------------------------------------------------------
    // Texto
    // ---------------------------------------------------------------------

    /// Título da página.
    pub fn heading(&mut self, text: &str) {
        self.text_line(text, HEADING, self.theme.colors.window_text);
    }

    /// Título de uma seção.
    pub fn subheading(&mut self, text: &str) {
        self.text_line(text, SUBHEADING, self.theme.colors.window_text);
    }

    pub fn label(&mut self, text: &str) {
        self.text_line(text, TEXT, self.theme.colors.window_text);
    }

    /// Texto apagado (descrições, dicas).
    pub fn label_dim(&mut self, text: &str) {
        self.text_line(text, TEXT, self.theme.colors.text_dim);
    }

    /// Texto comprido (descrições), quebrado em linhas na largura disponível.
    pub fn paragraph(&mut self, text: &str) {
        let width = self.available_width();
        let mut measure = |line: &str| self.measure(line, TEXT).0;
        let lines = crate::wrap::wrap_lines(text, width, &mut measure);
        let color = self.theme.colors.window_text;
        for line in lines {
            // Linha vazia (entre parágrafos): só o espaço.
            let shown = if line.is_empty() { " " } else { line.as_str() };
            self.text_line(shown, TEXT, color);
        }
    }

    fn text_line(&mut self, text: &str, size: f32, color: Color) {
        let (w, h) = self.measure(text, size);
        if self.horizontal {
            // Numa linha (`row`), o texto fica no meio da altura de um botão.
            let r = self.allocate(w, h.max(ROW));
            self.draw_text(text, r.x, r.y + (r.h - h) / 2.0, size, color, Some(r.w));
        } else {
            let r = self.allocate(0.0, h);
            self.draw_text(text, r.x, r.y, size, color, Some(r.w));
        }
    }

    /// Uma linha fina de separação.
    pub fn separator(&mut self) {
        let r = self.allocate(0.0, 1.0);
        self.fill(r, Color::hex(0x333333));
    }

    // ---------------------------------------------------------------------
    // Botões
    // ---------------------------------------------------------------------

    /// Botão: fundo cinza, mais claro com o mouse em cima, mais ainda apertado.
    pub fn button(&mut self, label: &str) -> Response {
        let (tw, _) = self.measure(label, TEXT);
        let id = self.next_id(label);
        let r = self.allocate(tw + 2.0 * 16.0, ROW);
        let resp = self.interact(id, r);
        let c = &self.theme.colors;
        let bg = if resp.pressed {
            c.control_pressed
        } else if resp.hovered {
            c.control_hover
        } else {
            c.control
        };
        let text_color = c.window_text;
        self.fill(r, bg);
        self.draw_text_in(label, r, r.x + 16.0, TEXT, text_color);
        resp
    }

    /// Botão de destaque (cor de destaque): a ação principal da página.
    pub fn accent_button(&mut self, label: &str) -> Response {
        let (tw, _) = self.measure(label, TEXT);
        let id = self.next_id(label);
        let r = self.allocate(tw + 2.0 * 16.0, ROW);
        let resp = self.interact(id, r);
        let accent = self.theme.colors.accent;
        self.fill(r, accent);
        if resp.hovered {
            self.stroke(r, 2.0, Color::hex(0xFFFFFF));
        }
        let text_color = self.theme.colors.window_text;
        self.draw_text_in(label, r, r.x + 16.0, TEXT, text_color);
        resp
    }

    /// Item do menu lateral (como nas Configurações do Windows 10): o escolhido tem
    /// uma barra azul à esquerda.
    pub fn nav_item(&mut self, label: &str, selected: bool) -> Response {
        let id = self.next_id(label);
        let r = self.allocate(0.0, 40.0);
        let resp = self.interact(id, r);
        let c = &self.theme.colors;
        let (hover_bg, accent, text_color) = (c.control, c.accent, c.window_text);
        if resp.hovered {
            self.fill(r, hover_bg);
        }
        if selected {
            self.fill(Rect::new(r.x, r.y + 8.0, 4.0, r.h - 16.0), accent);
        }
        self.draw_text_in(label, r, r.x + 16.0, TEXT, text_color);
        resp
    }

    /// Linha de lista que pode ser escolhida (fundo cinza quando escolhida).
    pub fn list_item(&mut self, label: &str, selected: bool) -> Response {
        let id = self.next_id(label);
        let r = self.allocate(0.0, ROW);
        let resp = self.interact(id, r);
        let c = &self.theme.colors;
        let bg = if selected {
            Some(c.control_hover)
        } else if resp.hovered {
            Some(c.control)
        } else {
            None
        };
        let text_color = c.window_text;
        if let Some(bg) = bg {
            self.fill(r, bg);
        }
        self.draw_text_in(label, r, r.x + 12.0, TEXT, text_color);
        resp
    }

    // ---------------------------------------------------------------------
    // Valores
    // ---------------------------------------------------------------------

    /// Interruptor do Windows 10 ("On"/"Off"): azul cheio ligado, só o contorno
    /// desligado.
    pub fn toggle(&mut self, label: &str, value: &mut bool) -> Response {
        self.label(label);
        let id = self.next_id(label);
        let r = self.allocate(0.0, 24.0);
        let switch = Rect::new(r.x, r.y + 2.0, 44.0, 20.0);
        let hit = Rect::new(r.x, r.y, 100.0, r.h);
        let mut resp = self.interact(id, hit);
        if resp.clicked {
            *value = !*value;
            resp.changed = true;
        }
        let c = &self.theme.colors;
        let (accent, white, border) = (c.accent, c.window_text, c.window_text);
        // A pílula com a bolinha (à direita = ligado), como no Windows 10.
        let knob_y = switch.y + switch.h / 2.0;
        if *value {
            self.pill(switch, 0.0, accent);
            self.circle(switch.x + switch.w - 10.0, knob_y, 5.0, 0.0, white);
        } else {
            self.pill(switch, 2.0, border);
            self.circle(switch.x + 10.0, knob_y, 5.0, 0.0, white);
        }
        let state = if *value { "On" } else { "Off" };
        let text_color = c.window_text;
        self.draw_text_in(state, r, switch.x + switch.w + 12.0, TEXT, text_color);
        resp
    }

    /// Caixa de seleção (quadrada, com o "✓" desenhado em traços).
    pub fn checkbox(&mut self, label: &str, value: &mut bool) -> Response {
        let id = self.next_id(label);
        let r = self.allocate(0.0, 24.0);
        let mut resp = self.interact(id, r);
        if resp.clicked {
            *value = !*value;
            resp.changed = true;
        }
        let c = &self.theme.colors;
        let (accent, border, text_color) = (c.accent, c.window_text, c.window_text);
        let boxr = Rect::new(r.x, r.y + 2.0, 20.0, 20.0);
        if *value {
            self.fill(boxr, accent);
            // O "✓": dois traços.
            self.fill(
                Rect::new(boxr.x + 4.0, boxr.y + 10.0, 4.0, 2.0),
                Color::hex(0xFFFFFF),
            );
            self.fill(
                Rect::new(boxr.x + 7.0, boxr.y + 11.0, 2.0, 3.0),
                Color::hex(0xFFFFFF),
            );
            self.fill(
                Rect::new(boxr.x + 9.0, boxr.y + 6.0, 2.0, 7.0),
                Color::hex(0xFFFFFF),
            );
            self.fill(
                Rect::new(boxr.x + 11.0, boxr.y + 5.0, 3.0, 2.0),
                Color::hex(0xFFFFFF),
            );
        } else {
            self.stroke(boxr, 2.0, border);
        }
        self.draw_text_in(label, r, boxr.x + boxr.w + 10.0, TEXT, text_color);
        resp
    }

    /// Opções exclusivas (botões de rádio, um por linha). Devolve se mudou.
    pub fn radio_group(&mut self, options: &[&str], selected: &mut usize) -> bool {
        let mut changed = false;
        for (i, option) in options.iter().enumerate() {
            let id = self.next_id(option);
            let r = self.allocate(0.0, 24.0);
            let resp = self.interact(id, r);
            if resp.clicked && *selected != i {
                *selected = i;
                changed = true;
            }
            let c = &self.theme.colors;
            let (accent, border, text_color) = (c.accent, c.window_text, c.window_text);
            // Círculo; o miolo azul marca a escolhida.
            let (cx, cy) = (r.x + 10.0, r.y + 12.0);
            self.circle(cx, cy, 10.0, 2.0, if *selected == i { accent } else { border });
            if *selected == i {
                self.circle(cx, cy, 5.0, 0.0, accent);
            }
            self.draw_text_in(option, r, r.x + 30.0, TEXT, text_color);
        }
        changed
    }

    /// Deslizante: trilho cinza, parte cheia azul e o pegador.
    pub fn slider(&mut self, label: &str, value: &mut f64, min: f64, max: f64) -> Response {
        self.label(label);
        let id = self.next_id(label);
        let r = self.allocate(0.0_f32.max(self.available_width().min(320.0)), 24.0);
        let mut resp = self.interact(id, r);
        if resp.down_or_clicked()
            && let Some((px, _)) = self.pointer()
        {
            let t = ((px - r.x) / r.w).clamp(0.0, 1.0) as f64;
            let new = min + t * (max - min);
            if (new - *value).abs() > f64::EPSILON {
                *value = new;
                resp.changed = true;
                self.mem.repaint = true;
            }
        }
        let t = ((*value - min) / (max - min)).clamp(0.0, 1.0) as f32;
        let c = &self.theme.colors;
        let (track, accent, thumb) = (c.control_border, c.accent, c.window_text);
        let mid = r.y + r.h / 2.0;
        self.fill(Rect::new(r.x, mid - 1.0, r.w, 2.0), track);
        self.fill(Rect::new(r.x, mid - 1.0, r.w * t, 2.0), accent);
        self.fill(Rect::new(r.x + r.w * t - 4.0, r.y, 8.0, r.h), thumb);
        resp
    }

    /// Campo de texto de uma linha. Clique para digitar; o texto entra no fim. `id_name`
    /// tem que ser único na área (é o identificador do campo).
    pub fn text_input(&mut self, id_name: &str, value: &mut String, placeholder: &str) -> Response {
        let width = self.available_width().min(360.0);
        self.text_input_width(id_name, value, placeholder, width)
    }

    /// Campo de texto com a largura escolhida (pontos).
    pub fn text_input_width(
        &mut self,
        id_name: &str,
        value: &mut String,
        placeholder: &str,
        width: f32,
    ) -> Response {
        self.edit_field(id_name, value, placeholder, width, Field::Text)
    }

    /// Campo de texto sem fundo nem borda: para quem desenha a moldura (a busca do
    /// gerenciador de arquivos, com a lupa ao lado).
    pub fn text_input_frameless(
        &mut self,
        id_name: &str,
        value: &mut String,
        placeholder: &str,
        width: f32,
    ) -> Response {
        self.edit_field(id_name, value, placeholder, width, Field::Frameless)
    }

    /// Campo de senha: mostra `•` no lugar das letras e não deixa copiar.
    pub fn password_input(&mut self, id_name: &str, value: &mut String, placeholder: &str) -> Response {
        let width = self.available_width().min(360.0);
        self.edit_field(id_name, value, placeholder, width, Field::Secret)
    }

    /// Campo de senha com a largura escolhida (pontos).
    pub fn password_input_width(
        &mut self,
        id_name: &str,
        value: &mut String,
        placeholder: &str,
        width: f32,
    ) -> Response {
        self.edit_field(id_name, value, placeholder, width, Field::Secret)
    }

    /// Ctrl+`letter` foi apertado neste quadro (com ou sem Shift).
    pub fn ctrl_pressed(&self, letter: char) -> bool {
        let lower = letter as u32;
        let upper = letter.to_ascii_uppercase() as u32;
        self.input
            .key_presses
            .iter()
            .any(|k| k.ctrl && !k.alt && (k.keysym == lower || k.keysym == upper))
    }

    /// O campo de uma linha (texto comum, sem moldura ou senha), com cursor e seleção
    /// como no Windows: clique põe o cursor, arrastar ou Shift+setas selecionam,
    /// Ctrl+A/C/X/V, Home/End, Delete. O que se seleciona vira a seleção do botão do
    /// meio, e o clique do meio cola no lugar do clique. A conta fica em `field_edit.rs`.
    fn edit_field(
        &mut self,
        id_name: &str,
        value: &mut String,
        placeholder: &str,
        width: f32,
        kind: Field,
    ) -> Response {
        let secret = kind == Field::Secret;
        // Identificador só pelo nome: o app pode dar o foco (`focus_text`).
        let id = self.stable_id(id_name);
        let r = self.allocate(width, ROW);
        let mut resp = self.interact(id, r);
        // O texto como aparece (a senha vira `•`, uma por letra).
        let shown = |value: &str| {
            if secret {
                "\u{2022}".repeat(value.chars().count())
            } else {
                value.to_string()
            }
        };
        let middle_pressed = resp.hovered && self.middle_pressed();
        if resp.hovered && (self.input.pressed || middle_pressed) {
            if self.mem.focused != Some(id) {
                self.mem.field_cursors.insert(id, FieldCursor::at_end(value));
            }
            self.mem.focused = Some(id);
            self.mem.focus_claimed = true;
        }
        let focused = self.mem.focused == Some(id);
        // Sem o foco, o campo esquece o cursor: ao ganhar o foco de novo (clique ou
        // `focus_text` do app, com o texto já trocado), o cursor começa no fim.
        if !focused {
            self.mem.field_cursors.remove(&id);
        }
        let mut cursor = self
            .mem
            .field_cursors
            .get(&id)
            .copied()
            .unwrap_or(FieldCursor::at_end(value));
        cursor.clamp(value);
        let text_x = r.x + 10.0;
        if focused {
            let before = cursor;
            resp.changed |= self.field_mouse(id, r, text_x, &shown(value), &mut cursor, middle_pressed);
            resp.changed |= self.field_keys(value, &mut cursor, secret);
            // Seleção nova: vira a seleção do botão do meio (senha nunca).
            let selection_changed = cursor.selection() != before.selection();
            if selection_changed
                && !secret
                && let Some(text) = cursor.selected_text(value)
            {
                self.mem.primary_request = Some(text);
            }
            self.mem.field_cursors.insert(id, cursor);
        }
        let c = &self.theme.colors;
        let (bg, accent, border, text_color, dim) =
            (c.window, c.accent, c.control_border, c.window_text, c.text_dim);
        if kind != Field::Frameless {
            self.fill(r, bg);
            self.stroke(r, 2.0, if focused { accent } else { border });
        }
        if value.is_empty() && !focused {
            self.draw_text_in(placeholder, r, text_x, TEXT, dim);
            return resp;
        }
        self.draw_field_text(r, &shown(value), focused.then_some(cursor), text_color, accent);
        resp
    }

    /// O botão do meio foi apertado neste quadro.
    fn middle_pressed(&self) -> bool {
        self.input
            .buttons
            .iter()
            .any(|b| b.button == crate::input::MouseButton::Middle && b.pressed)
    }

    /// As bordas entre as letras de `shown`, em pontos desde o começo do texto.
    fn letter_edges(&mut self, shown: &str) -> Vec<f32> {
        let mut edges = vec![0.0];
        let mut prefix = String::new();
        for letter in shown.chars() {
            prefix.push(letter);
            edges.push(self.measure(&prefix, TEXT).0);
        }
        edges
    }

    /// Quanto o texto anda para a esquerda para o cursor caber no campo.
    fn field_scroll(&mut self, r: Rect, shown: &str, cursor: usize) -> f32 {
        let before: String = shown.chars().take(cursor).collect();
        let cursor_x = self.measure(&before, TEXT).0;
        (cursor_x - (r.w - 20.0)).max(0.0)
    }

    /// O mouse num campo com o foco: apertar põe o cursor (com Shift, estende a
    /// seleção), arrastar seleciona, o clique do meio põe o cursor e pede a seleção do
    /// botão do meio. Devolve se o texto mudou (nunca: a colagem chega depois).
    fn field_mouse(
        &mut self,
        id: Id,
        r: Rect,
        text_x: f32,
        shown: &str,
        cursor: &mut FieldCursor,
        middle_pressed: bool,
    ) -> bool {
        // Em pontos da área (dentro de uma área com rolagem, já descontada).
        let Some((x, y)) = self.pointer() else {
            self.mem.field_dragging = None;
            return false;
        };
        let inside = r.contains((x, y));
        let pressed = inside && self.input.pressed;
        let dragging = self.mem.field_dragging == Some(id) && self.input.button_down;
        if !self.input.button_down {
            self.mem.field_dragging = None;
        }
        if !pressed && !dragging && !middle_pressed {
            return false;
        }
        let scroll = self.field_scroll(r, shown, cursor.cursor);
        let edges = self.letter_edges(shown);
        let index = crate::field_edit::index_at_x(&edges, x - text_x + scroll);
        if pressed {
            cursor.move_to(index, self.input.shift);
            self.mem.field_dragging = Some(id);
        } else if dragging {
            cursor.move_to(index, true);
        } else {
            // Clique do meio: cola no lugar do clique (a seleção chega depois).
            cursor.move_to(index, false);
            self.mem.primary_paste_request = true;
            self.mem.primary_paste_field = Some(id);
        }
        false
    }

    /// As teclas num campo com o foco. Devolve se o texto mudou.
    fn field_keys(&mut self, value: &mut String, cursor: &mut FieldCursor, secret: bool) -> bool {
        use crate::input::{Key, TextEdit};
        let mut changed = false;
        for edit in self.input.typing.clone() {
            match edit {
                TextEdit::Insert(text) => {
                    cursor.insert(value, &text);
                    changed = true;
                }
                TextEdit::Backspace => changed |= cursor.backspace(value),
            }
        }
        // Shift segurado, ou vindo junto com a tecla (o mesmo aperto).
        let shift = self.input.shift || self.input.key_presses.iter().any(|k| k.shift);
        for key in self.input.keys.clone() {
            match key {
                Key::Left => cursor.left(shift),
                Key::Right => cursor.right(value, shift),
                Key::Home => cursor.move_to(0, shift),
                Key::End => cursor.move_to(crate::field_edit::char_count(value), shift),
                Key::Delete => changed |= cursor.delete(value),
                _ => {}
            }
        }
        if self.ctrl_pressed('a') {
            cursor.select_all(value);
        }
        // Copiar e recortar: o trecho selecionado. Senha não se copia.
        let selected = cursor.selected_text(value).filter(|_| !secret);
        if self.ctrl_pressed('c')
            && let Some(text) = selected.clone()
        {
            self.mem.copy_request = Some(crate::clipboard::CopyRequest::Text(text));
        }
        if self.ctrl_pressed('x')
            && let Some(text) = selected
        {
            self.mem.copy_request = Some(crate::clipboard::CopyRequest::Text(text));
            changed |= cursor.backspace(value);
        }
        // Ctrl+V cola (a primeira linha) no cursor, no lugar da seleção.
        if self.ctrl_pressed('v') {
            self.mem.paste_request = Some(crate::clipboard::PasteRequest::Text);
        }
        if let Some(pasted) = self.input.pasted.clone() {
            cursor.insert(value, pasted.lines().next().unwrap_or(""));
            changed = true;
        }
        // A seleção do botão do meio chegou para este campo.
        let primary_here = self.mem.primary_paste_field == self.mem.focused;
        if primary_here && let Some(pasted) = self.input.primary_pasted.clone() {
            self.mem.primary_paste_field = None;
            cursor.insert(value, pasted.lines().next().unwrap_or(""));
            changed = true;
        }
        changed
    }

    /// O texto do campo, a seleção (fundo na cor de destaque) e o cursor, recortados
    /// dentro do campo e andando para a esquerda quando o cursor passa do fim.
    fn draw_field_text(
        &mut self,
        r: Rect,
        shown: &str,
        cursor: Option<FieldCursor>,
        color: Color,
        accent: Color,
    ) {
        let scroll = match cursor {
            Some(c) => self.field_scroll(r, shown, c.cursor),
            None => 0.0,
        };
        let text_x = r.x + 10.0 - scroll;
        let (cx, cy) = (self.px(r.x) + self.offset.0, self.px(r.y) + self.offset.1);
        let (cw, ch) = (self.px(r.w).max(1), self.px(r.h).max(1));
        self.list.clip_start(cx, cy, cw, ch);
        let x_of = |ui: &mut Ui, index: usize| {
            let before: String = shown.chars().take(index).collect();
            text_x + ui.measure(&before, TEXT).0
        };
        if let Some((start, end)) = cursor.and_then(|c| c.selection()) {
            let (x0, x1) = (x_of(self, start), x_of(self, end));
            self.fill(Rect::new(x0, r.y + 6.0, x1 - x0, r.h - 12.0), accent);
        }
        let (_, h) = self.measure(shown, TEXT);
        self.draw_text(shown, text_x, r.y + (r.h - h) / 2.0, TEXT, color, None);
        if let Some(c) = cursor {
            // O cursor de texto: uma barra fina.
            let x = x_of(self, c.cursor);
            self.fill(Rect::new(x, r.y + 7.0, 1.0, r.h - 14.0), color);
        }
        self.list.clip_end();
    }

    /// Ícone de pasta ou de arquivo (desenhado por código) em `[x, y]` com `size` pontos.
    pub fn file_icon(&mut self, icon: clover_draw::file_icons::FileIcon, x: f32, y: f32, size: f32) {
        let size_px = self.px(size);
        let mut image = Pixmap::new(size_px.max(1) as u32, size_px.max(1) as u32);
        if let Some(pm) = image.as_mut() {
            clover_draw::file_icons::draw_file_icon(pm, icon, [0, 0, size_px]);
        }
        let (x, y) = (self.px(x), self.px(y));
        self.push_image(image, x, y);
    }

    /// Ícone de barra de ferramentas (traços finos, `clover_draw::tool_icons`) com o
    /// canto em `(x, y)` e `size` pontos de lado.
    pub fn tool_icon(
        &mut self,
        icon: clover_draw::tool_icons::ToolIcon,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    ) {
        let size_px = self.px(size).max(1);
        let mut image = Pixmap::new(size_px as u32, size_px as u32);
        if let Some(pm) = image.as_mut() {
            clover_draw::tool_icons::draw_tool_icon(pm, icon, 0.0, 0.0, size_px as f32, color);
        }
        let (x, y) = (self.px(x), self.px(y));
        self.push_image(image, x, y);
    }

    /// Ícone do app Configurações (traços finos, `clover_draw::settings_icons`) com o
    /// canto em `(x, y)` e `size` pontos de lado, desenhado já no tamanho em pixels
    /// (nítido em qualquer escala).
    pub fn settings_icon(
        &mut self,
        icon: clover_draw::settings_icons::SettingsIcon,
        x: f32,
        y: f32,
        size: f32,
        color: Color,
    ) {
        let size_px = self.px(size).max(1);
        let mut image = Pixmap::new(size_px as u32, size_px as u32);
        if let Some(pm) = image.as_mut() {
            clover_draw::settings_icons::draw_settings_icon(pm, icon, 0.0, 0.0, size_px as f32, color);
        }
        let (x, y) = (self.px(x), self.px(y));
        self.push_image(image, x, y);
    }

    /// Uma imagem (ícone) já no tamanho certo, em `size` pontos.
    pub fn image(&mut self, image: &Pixmap, size: f32) {
        let r = self.allocate(size, size);
        let (x, y) = (self.px(r.x), self.px(r.y));
        self.push_image(Some(image.clone()), x, y);
    }

    /// Desenha uma imagem com o canto em `(x, y)` (pontos), sem ocupar espaço no
    /// layout. A imagem já deve estar em pixels da tela (tamanho × `ui.scale()`).
    pub fn draw_image(&mut self, image: &Pixmap, x: f32, y: f32) {
        let (x, y) = (self.px(x), self.px(y));
        self.push_image(Some(image.clone()), x, y);
    }

    // ---------------------------------------------------------------------
    // Layout
    // ---------------------------------------------------------------------

    /// Coluna da esquerda (menu lateral) com `width` pontos e fundo `bg`. Depois desta
    /// chamada, o resto do `ui` é a parte da direita:
    ///
    /// ```ignore
    /// ui.sidebar(240.0, bg, |ui| { ui.nav_item("Mouse", true); });
    /// ui.heading("Mouse"); // já na direita
    /// ```
    pub fn sidebar(&mut self, width: f32, bg: Color, f: impl FnOnce(&mut Ui)) {
        let top = self.cursor.1;
        let height = self.area.y + self.area.h - top;
        let left = Rect::new(self.cursor.0, top, width, height);
        self.fill(left, bg);
        self.sub_area(left, 1, f);
        // O resto vira a área da direita.
        self.area = Rect::new(
            left.x + width,
            top,
            self.area.x + self.area.w - left.x - width,
            height,
        );
        self.cursor = (self.area.x, self.area.y);
        self.id_salt = self.id_salt.wrapping_mul(31).wrapping_add(2);
    }

    /// O retângulo inteiro desta área (para centralizar coisas).
    pub fn area_rect(&self) -> Rect {
        self.area
    }

    /// Roda `f` num retângulo escolhido, com layout próprio de cima para baixo
    /// (ex.: uma coluna no meio da tela). O layout de fora não anda.
    pub fn region(&mut self, rect: Rect, f: impl FnOnce(&mut Ui)) {
        let salt = (rect.x as u64).wrapping_mul(7919) ^ (rect.y as u64);
        self.sub_area(rect, salt, f);
    }

    /// Roda `f` numa parte da área (mesmo desenho, layout próprio).
    pub(crate) fn sub_area(&mut self, rect: Rect, salt: u64, f: impl FnOnce(&mut Ui)) {
        let (saved_area, saved_cursor, saved_h, saved_salt) =
            (self.area, self.cursor, self.horizontal, self.id_salt);
        self.area = rect;
        self.cursor = (rect.x, rect.y);
        self.horizontal = false;
        self.id_salt = saved_salt.wrapping_mul(31).wrapping_add(salt);
        f(self);
        self.area = saved_area;
        self.cursor = saved_cursor;
        self.horizontal = saved_h;
        self.id_salt = saved_salt;
    }

    /// Área com rolagem de `height` pontos (0 = o resto da altura). O conteúdo que
    /// passa das bordas é cortado; a rodinha do mouse rola.
    pub fn scroll_area(&mut self, id_name: &str, height: f32, f: impl FnOnce(&mut Ui)) {
        let id = self.next_id(id_name);
        let height = if height <= 0.0 {
            self.area.y + self.area.h - self.cursor.1
        } else {
            height
        };
        let rect = self.allocate(0.0, height);
        let hovered = self.pointer().is_some_and(|p| rect.contains(p));

        // Rola com a rodinha, sem passar do fim do conteúdo (medido no quadro anterior).
        let content = self.mem.content_height.get(&id).copied().unwrap_or(0.0);
        let max_scroll = (content - rect.h).max(0.0);
        let mut scroll = self.mem.scroll.get(&id).copied().unwrap_or(0.0);
        // A rodinha é aplicada depois do conteúdo (abaixo): se houver uma área com
        // rolagem dentro desta e o mouse estiver nela, só ela rola.
        if let Some(wanted) = self.mem.reveal.remove(&id) {
            scroll = scroll_to_show(scroll, rect.h, wanted.y, wanted.h);
        }
        // Barra de rolagem (só quando o conteúdo não cabe): arrastar o pegador rola.
        let scrollable = max_scroll > 0.0;
        let bar = Rect::new(rect.x + rect.w - SCROLLBAR_W, rect.y, SCROLLBAR_W, rect.h);
        let bar_id = id ^ 0x5C2011;
        let bar_resp = self.interact(bar_id, bar);
        if scrollable
            && bar_resp.down_or_clicked()
            && let Some((_, y)) = self.pointer()
        {
            scroll = scroll_for_pointer(y - rect.y, rect.h, content);
        }
        scroll = scroll.clamp(0.0, max_scroll);
        self.mem.scroll.insert(id, scroll);
        let content_w = if scrollable { rect.w - SCROLLBAR_W } else { rect.w };

        // Só o que cair dentro da área aparece (o recorte); o conteúdo é desenhado
        // a partir do canto dela.
        let (rx, ry) = (self.px(rect.x) + self.offset.0, self.px(rect.y) + self.offset.1);
        let (pw, ph) = (self.px(rect.w).max(1), self.px(rect.h).max(1));
        self.list.clip_start(rx, ry, pw, ph);
        let mut child = Ui {
            list: &mut *self.list,
            offset: (rx, ry),
            text: &mut *self.text,
            theme: self.theme,
            input: self.input,
            mem: &mut *self.mem,
            scale: self.scale,
            // O conteúdo já começa `scroll` acima (o cursor): o mouse não desconta de novo.
            origin: (self.origin.0 + rect.x, self.origin.1 + rect.y),
            area: Rect::new(0.0, 0.0, content_w, f32::MAX / 4.0),
            cursor: (0.0, 0.0),
            horizontal: false,
            row_height: 0.0,
            counter: 0,
            id_salt: id,
            in_overlay: self.in_overlay,
        };
        // O conteúdo começa `scroll` pontos acima do topo visível.
        child.cursor.1 = -scroll;
        child.area.y = -scroll;
        f(&mut child);
        let content_height = child.cursor.1 + scroll;
        self.mem.content_height.insert(id, content_height);
        self.apply_wheel(id, hovered, scroll, (content_height - rect.h).max(0.0));

        self.list.clip_end();
        if scrollable {
            let (thumb_y, thumb_h) = thumb_span(scroll, rect.h, content);
            let color = if bar_resp.pressed || bar_resp.hovered {
                SCROLL_THUMB_HOVER
            } else {
                SCROLL_THUMB
            };
            self.fill(
                Rect::new(bar.x + 3.0, rect.y + thumb_y, SCROLLBAR_W - 6.0, thumb_h),
                color,
            );
        }
    }
}

impl Ui<'_> {
    /// A rodinha numa área com rolagem `id` (chamado depois do conteúdo dela). Quem
    /// rola é a área mais de dentro sob o mouse que ainda tem para onde rolar; a nova
    /// posição aparece no próximo quadro (pedido logo em seguida).
    pub(crate) fn apply_wheel(&mut self, id: Id, hovered: bool, scroll: f32, max_scroll: f32) {
        let can_scroll = max_scroll > 0.0;
        if !hovered || !can_scroll || self.mem.wheel_used || self.input.scroll == 0.0 {
            return;
        }
        self.mem.wheel_used = true;
        let wheeled = (scroll + self.input.scroll).clamp(0.0, max_scroll);
        if wheeled != scroll {
            self.mem.scroll.insert(id, wheeled);
            self.mem.repaint = true;
        }
    }
}

/// Largura da barra de rolagem e as cores do pegador (cinza chapado do Windows 10).
const SCROLLBAR_W: f32 = 12.0;
const SCROLL_THUMB: Color = Color::hex(0x4D4D4D);
const SCROLL_THUMB_HOVER: Color = Color::hex(0x7A7A7A);
/// O pegador nunca fica menor que isto (dá para pegar com o mouse).
const MIN_THUMB: f32 = 24.0;

/// O pegador da barra: (topo, altura) dentro da área de `view` pontos de altura que
/// mostra `content` pontos de conteúdo, rolada `scroll` pontos.
pub(crate) fn thumb_span(scroll: f32, view: f32, content: f32) -> (f32, f32) {
    let height = (view * view / content).clamp(MIN_THUMB.min(view), view);
    let max_scroll = (content - view).max(1.0);
    let top = (scroll / max_scroll) * (view - height);
    (top, height)
}

/// A rolagem para mostrar inteiro o pedaço `start..start + size` do conteúdo numa
/// área de `view` pontos rolada `scroll`: mexe o mínimo (nada, se já aparece).
pub(crate) fn scroll_to_show(scroll: f32, view: f32, start: f32, size: f32) -> f32 {
    if start < scroll {
        start
    } else if start + size > scroll + view {
        start + size - view
    } else {
        scroll
    }
}

/// Quanto rolar com o mouse em `y` (a partir do topo da área): o meio do pegador
/// fica sob o mouse.
pub(crate) fn scroll_for_pointer(y: f32, view: f32, content: f32) -> f32 {
    let (_, height) = thumb_span(0.0, view, content);
    let free = (view - height).max(1.0);
    let fraction = ((y - height / 2.0) / free).clamp(0.0, 1.0);
    fraction * (content - view).max(0.0)
}

/// Espaço padrão entre widgets (para quem monta layouts próprios).
pub const GAP: f32 = SPACING;

/// Identificador de um widget feito à mão (para `Ui::interact`).
pub fn id_from(name: &str) -> Id {
    let mut hash: u64 = 1469598103934665603;
    for b in name.bytes() {
        hash = (hash ^ b as u64).wrapping_mul(1099511628211);
    }
    hash
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::input::Input;
    use crate::ui::Memory;
    use clover_config::Theme;
    use clover_draw::text::Text;

    /// Roda um quadro com a entrada dada e devolve o que `f` devolver.
    pub(crate) fn frame<T>(mem: &mut Memory, input: &Input, f: impl FnOnce(&mut Ui) -> T) -> (T, Pixmap) {
        let theme = Theme::default();
        let mut text = Text::new();
        let mut list = clover_draw::draw_list::DrawList::new(400, 300);
        let mut ui = Ui::new(&mut list, &mut text, &theme, input, mem, 1.0);
        let out = f(&mut ui);
        ui.finish();
        // Os testes conferem os pixels do plano B (a mesma lista, no processador).
        let mut pm = Pixmap::new(400, 300).unwrap();
        list.paint(&mut pm, &mut text);
        (out, pm)
    }

    pub(crate) fn at(x: f32, y: f32) -> Input {
        Input {
            pointer: Some((x, y)),
            ..Input::default()
        }
    }

    #[test]
    fn button_click_needs_press_and_release_on_it() {
        let mut mem = Memory::default();
        // Aperta em cima...
        let press = Input {
            pressed: true,
            button_down: true,
            ..at(10.0, 10.0)
        };
        let (r, pm) = frame(&mut mem, &press, |ui| ui.button("OK"));
        assert!(r.pressed && !r.clicked);
        assert_eq!(clover_draw::pixel(&pm, 5, 5), Some(Color::hex(0x666666)));
        // ...e solta em cima: clicou.
        let release = Input {
            released: true,
            ..at(12.0, 12.0)
        };
        let (r, _) = frame(&mut mem, &release, |ui| ui.button("OK"));
        assert!(r.clicked);
        // Apertar fora e soltar em cima não conta.
        let press_out = Input {
            pressed: true,
            button_down: true,
            ..at(300.0, 200.0)
        };
        frame(&mut mem, &press_out, |ui| ui.button("OK"));
        let (r, _) = frame(&mut mem, &release, |ui| ui.button("OK"));
        assert!(!r.clicked);
    }

    #[test]
    fn scroll_to_show_moves_the_least() {
        // Já aparece: não mexe.
        assert_eq!(scroll_to_show(0.0, 100.0, 40.0, 20.0), 0.0);
        // Abaixo do fim: a base do item encosta embaixo.
        assert_eq!(scroll_to_show(0.0, 100.0, 120.0, 20.0), 40.0);
        // Acima do topo: o item encosta em cima.
        assert_eq!(scroll_to_show(80.0, 100.0, 30.0, 20.0), 30.0);
    }

    #[test]
    fn reveal_scrolls_the_area_to_the_item() {
        // Uma lista de 50 linhas de 20 pontos numa área de 100: pedir a linha 30
        // rola até ela aparecer (no quadro seguinte).
        let mut mem = Memory::default();
        let draw = |mem: &mut Memory, reveal: bool| {
            frame(mem, &Input::default(), |ui| {
                ui.scroll_area("rows", 100.0, |ui| {
                    for i in 0..50 {
                        let r = ui.allocate_tight(0.0, 20.0);
                        if reveal && i == 30 {
                            ui.reveal(r);
                        }
                    }
                });
            });
        };
        draw(&mut mem, false);
        draw(&mut mem, true);
        draw(&mut mem, false);
        let scroll = mem.scroll.values().copied().next().unwrap();
        // A linha 30 vai de 600 a 620: rolando 520, a base dela encosta embaixo.
        assert_eq!(scroll, 520.0);
    }

    #[test]
    fn slider_takes_a_click_that_arrives_whole() {
        // O toque do touchpad (e um clique rápido) manda apertar e soltar no mesmo
        // quadro: o deslizante tem que ir para onde foi o toque mesmo assim.
        let mut mem = Memory::default();
        let mut value = 0.0;
        // Primeiro quadro só para saber onde fica o trilho.
        let (rect, _) = frame(&mut mem, &Input::default(), |ui| {
            ui.slider("Speed", &mut value, 0.0, 100.0).rect
        });
        let tap = Input {
            pressed: true,
            released: true,
            ..at(rect.x + rect.w * 0.75, rect.y + rect.h / 2.0)
        };
        let (resp, _) = frame(&mut mem, &tap, |ui| ui.slider("Speed", &mut value, 0.0, 100.0));
        assert!(resp.changed);
        assert!((value - 75.0).abs() < 1.0, "value = {value}");
    }

    #[test]
    fn settings_icon_draws_at_its_place() {
        let mut mem = Memory::default();
        let white = Color::hex(0xFFFFFF);
        let (_, pm) = frame(&mut mem, &Input::default(), |ui| {
            ui.settings_icon(
                clover_draw::settings_icons::SettingsIcon::Back,
                20.0,
                30.0,
                16.0,
                white,
            );
        });
        // A linha do "voltar" fica em y = 7 do ícone.
        assert_eq!(clover_draw::pixel(&pm, 30, 37), Some(white));
        assert_eq!(clover_draw::pixel(&pm, 30, 20).unwrap().a, 0);
    }

    #[test]
    fn toggle_flips() {
        let mut mem = Memory::default();
        let mut on = false;
        // O rótulo ocupa a primeira linha; o interruptor vem logo abaixo (y ~ 28).
        let press = Input {
            pressed: true,
            button_down: true,
            ..at(20.0, 36.0)
        };
        frame(&mut mem, &press, |ui| ui.toggle("Wi-Fi", &mut on));
        let release = Input {
            released: true,
            ..at(20.0, 36.0)
        };
        let (r, _) = frame(&mut mem, &release, |ui| ui.toggle("Wi-Fi", &mut on));
        assert!(on && r.changed);
    }

    #[test]
    fn text_input_types_when_focused() {
        let mut mem = Memory::default();
        let mut value = String::new();
        // Digitar sem foco não faz nada.
        let typing = Input {
            typing: vec![crate::input::TextEdit::Insert("abc".into())],
            ..at(300.0, 250.0)
        };
        frame(&mut mem, &typing, |ui| ui.text_input("name", &mut value, "Name"));
        assert!(value.is_empty());
        // Clica no campo e digita.
        let click = Input {
            pressed: true,
            button_down: true,
            ..at(20.0, 10.0)
        };
        frame(&mut mem, &click, |ui| ui.text_input("name", &mut value, "Name"));
        frame(&mut mem, &typing, |ui| ui.text_input("name", &mut value, "Name"));
        assert_eq!(value, "abc");
        let back = Input {
            typing: vec![crate::input::TextEdit::Backspace],
            ..at(20.0, 10.0)
        };
        frame(&mut mem, &back, |ui| ui.text_input("name", &mut value, "Name"));
        assert_eq!(value, "ab");
        // Clique fora tira o foco.
        let outside = Input {
            pressed: true,
            button_down: true,
            ..at(300.0, 250.0)
        };
        frame(&mut mem, &outside, |ui| ui.text_input("name", &mut value, "Name"));
        frame(&mut mem, &typing, |ui| ui.text_input("name", &mut value, "Name"));
        assert_eq!(value, "ab");
    }

    /// Clica no campo "name" em `x` (pontos da janela) num quadro.
    fn click_field(mem: &mut Memory, value: &mut String, x: f32) {
        let press = Input {
            pressed: true,
            button_down: true,
            ..at(x, 10.0)
        };
        frame(mem, &press, |ui| ui.text_input("name", value, "Name"));
        let release = Input {
            released: true,
            ..at(x, 10.0)
        };
        frame(mem, &release, |ui| ui.text_input("name", value, "Name"));
    }

    #[test]
    fn campo_com_cursor_e_selecao() {
        let mut mem = Memory::default();
        let mut value = String::from("hello");
        // Clique bem no começo do texto (x 10 = onde o texto começa): cursor no 0.
        click_field(&mut mem, &mut value, 11.0);
        let typing = Input {
            typing: vec![crate::input::TextEdit::Insert(">".into())],
            ..at(11.0, 10.0)
        };
        frame(&mut mem, &typing, |ui| ui.text_input("name", &mut value, "Name"));
        assert_eq!(value, ">hello");
        // Shift+End seleciona até o fim: vira a seleção do botão do meio.
        let shift_end = Input {
            keys: vec![crate::input::Key::End],
            shift: true,
            ..at(11.0, 10.0)
        };
        frame(&mut mem, &shift_end, |ui| {
            ui.text_input("name", &mut value, "Name")
        });
        assert_eq!(mem.primary_request.take().as_deref(), Some("hello"));
        // Digitar troca o trecho selecionado.
        frame(&mut mem, &typing, |ui| ui.text_input("name", &mut value, "Name"));
        assert_eq!(value, ">>");
    }

    #[test]
    fn clique_do_meio_cola_no_lugar_do_clique() {
        let mut mem = Memory::default();
        let mut value = String::from("world");
        let middle = Input {
            buttons: vec![crate::input::ButtonEvent {
                button: crate::input::MouseButton::Middle,
                pressed: true,
            }],
            ..at(11.0, 10.0)
        };
        frame(&mut mem, &middle, |ui| ui.text_input("name", &mut value, "Name"));
        assert!(mem.primary_paste_request);
        // A seleção chega num quadro seguinte e entra onde foi o clique (no começo).
        let arrived = Input {
            primary_pasted: Some("hello ".into()),
            ..at(11.0, 10.0)
        };
        frame(&mut mem, &arrived, |ui| ui.text_input("name", &mut value, "Name"));
        assert_eq!(value, "hello world");
    }

    #[test]
    fn senha_nao_publica_selecao() {
        let mut mem = Memory::default();
        let mut value = String::from("secret");
        let press = Input {
            pressed: true,
            button_down: true,
            ..at(20.0, 10.0)
        };
        frame(&mut mem, &press, |ui| ui.password_input("pw", &mut value, ""));
        let select_all = Input {
            key_presses: vec![crate::input::KeyPress {
                keysym: 'a' as u32,
                ctrl: true,
                ..Default::default()
            }],
            ..at(20.0, 10.0)
        };
        frame(&mut mem, &select_all, |ui| {
            ui.password_input("pw", &mut value, "")
        });
        assert!(mem.primary_request.is_none());
    }

    #[test]
    fn scrollbar_thumb() {
        // Metade do conteúdo cabe: o pegador tem metade da altura.
        assert_eq!(thumb_span(0.0, 100.0, 200.0), (0.0, 50.0));
        // No fim da rolagem, o pegador encosta embaixo.
        assert_eq!(thumb_span(100.0, 100.0, 200.0), (50.0, 50.0));
        // Conteúdo enorme: o pegador não some.
        assert_eq!(thumb_span(0.0, 100.0, 100_000.0).1, MIN_THUMB);
        // Mouse no meio da barra: metade da rolagem.
        assert_eq!(scroll_for_pointer(50.0, 100.0, 200.0), 50.0);
        assert_eq!(scroll_for_pointer(0.0, 100.0, 200.0), 0.0);
        assert_eq!(scroll_for_pointer(100.0, 100.0, 200.0), 100.0);
    }

    #[test]
    fn wheel_scrolls_only_the_inner_area() {
        // Uma lista que rola dentro de uma página que também rola (o seletor de imagem
        // dentro das Configurações): com o mouse na lista, só ela rola.
        let mut mem = Memory::default();
        let draw = |ui: &mut Ui| {
            ui.scroll_area("page", 200.0, |ui| {
                ui.scroll_area("inner", 100.0, |ui| {
                    for _ in 0..30 {
                        ui.allocate_tight(0.0, 20.0);
                    }
                });
                ui.allocate_tight(0.0, 600.0);
            })
        };
        frame(&mut mem, &at(50.0, 50.0), draw);
        let wheel = Input {
            scroll: 40.0,
            ..at(50.0, 50.0)
        };
        frame(&mut mem, &wheel, draw);
        let mut moved: Vec<f32> = mem.scroll.values().copied().filter(|s| *s > 0.0).collect();
        moved.sort_by(f32::total_cmp);
        assert_eq!(moved, vec![40.0]);
        // A de dentro é a que tem conteúdo de 600 (30 linhas de 20).
        let inner = mem
            .content_height
            .iter()
            .find(|(_, h)| **h == 600.0)
            .map(|(id, _)| *id);
        assert_eq!(mem.scroll.get(&inner.unwrap()), Some(&40.0));
    }

    #[test]
    fn scroll_area_clips_and_scrolls() {
        let mut mem = Memory::default();
        let draw = |ui: &mut Ui| {
            ui.scroll_area("list", 100.0, |ui| {
                for i in 0..20 {
                    ui.list_item(&format!("Item {i}"), i == 0);
                }
            })
        };
        // Primeiro quadro: mede o conteúdo. O item escolhido (cinza) aparece no topo.
        let (_, pm) = frame(&mut mem, &at(390.0, 290.0), draw);
        assert_eq!(clover_draw::pixel(&pm, 300, 5), Some(Color::hex(0x454545)));
        // Nada é desenhado abaixo da área (y >= 100).
        assert_eq!(clover_draw::pixel(&pm, 300, 150).unwrap().a, 0);
        // Rolar para baixo com o mouse em cima: o item 0 sai do topo.
        let wheel = Input {
            scroll: 60.0,
            ..at(50.0, 50.0)
        };
        frame(&mut mem, &wheel, draw);
        // A rodinha vale a partir do quadro seguinte (que o app pede na hora).
        assert!(mem.repaint);
        let (_, pm) = frame(&mut mem, &at(50.0, 50.0), draw);
        assert_ne!(clover_draw::pixel(&pm, 300, 5), Some(Color::hex(0x454545)));
        // Não rola além do fim.
        let far = Input {
            scroll: 10_000.0,
            ..at(50.0, 50.0)
        };
        frame(&mut mem, &far, draw);
        let max = mem.content_height.values().next().copied().unwrap() - 100.0;
        assert!(mem.scroll.values().all(|s| *s <= max + 0.5));
    }
}
