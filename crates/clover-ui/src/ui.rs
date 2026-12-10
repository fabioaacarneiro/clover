//! O núcleo do modo imediato: a cada desenho, o app chama os widgets em ordem
//! (`ui.button(...)`, `ui.toggle(...)`) e cada um se desenha e responde ao mouse e
//! ao teclado na hora. Não há árvore de widgets guardada: só a pouca memória que
//! precisa durar entre quadros (`Memory`: foco, rolagem, botão apertado).

use std::collections::HashMap;

use clover_config::Theme;
use clover_draw::text::{Style, Text};
use std::sync::Arc;

use clover_draw::draw_list::DrawList;
use clover_draw::{Color, Pixmap};

use crate::input::Input;

/// Dois cliques no mesmo widget dentro deste tempo = duplo clique.
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(500);

/// Espaço entre widgets (pontos lógicos).
pub const SPACING: f32 = 8.0;

/// Retângulo em pontos lógicos.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, p: (f32, f32)) -> bool {
        p.0 >= self.x && p.0 < self.x + self.w && p.1 >= self.y && p.1 < self.y + self.h
    }
}

/// Identificador de um widget entre um quadro e outro.
pub type Id = u64;

/// O que dura entre quadros.
#[derive(Default)]
pub struct Memory {
    /// O widget que recebeu o "apertar" (o clique só vale se soltar em cima dele).
    pub active: Option<Id>,
    /// O campo de texto com o foco do teclado.
    pub focused: Option<Id>,
    /// Neste quadro algum campo de texto pegou o clique (senão o foco sai).
    pub focus_claimed: bool,
    /// Rolagem de cada área com rolagem.
    pub scroll: HashMap<Id, f32>,
    /// Altura do conteúdo de cada área com rolagem (do quadro anterior).
    pub content_height: HashMap<Id, f32>,
    /// Neste quadro uma área com rolagem já usou a rodinha: com uma área dentro da
    /// outra, só a de dentro (a mais perto do mouse) rola.
    pub wheel_used: bool,
    /// Pedidos de "role até mostrar isto" (`Ui::reveal`): por área, o retângulo em
    /// coordenadas do conteúdo. A área atende no quadro seguinte.
    pub reveal: HashMap<Id, Rect>,
    /// Último clique: em qual widget e quando (para o duplo clique).
    pub last_click: Option<(Id, std::time::Instant)>,
    /// Algo mudou no meio do desenho (um clique): desenhar de novo logo em seguida,
    /// para a parte já desenhada mostrar o estado novo.
    pub repaint: bool,
    /// Pedidos à área de transferência neste quadro (a janela atende no fim).
    pub copy_request: Option<crate::clipboard::CopyRequest>,
    pub paste_request: Option<crate::clipboard::PasteRequest>,
    /// Pedidos à seleção do botão do meio neste quadro (`primary.rs`).
    pub primary_request: Option<String>,
    pub primary_paste_request: bool,
    /// O campo que pediu a seleção do botão do meio (ela entra nele quando chegar).
    pub primary_paste_field: Option<Id>,
    /// Cursor e seleção de cada campo de texto (`field_edit.rs`).
    pub field_cursors: HashMap<Id, crate::field_edit::FieldCursor>,
    /// O campo em que o botão esquerdo foi apertado e ainda está seguro (arrastar
    /// seleciona).
    pub field_dragging: Option<Id>,
    /// O menu suspenso aberto (só um por vez).
    pub open_dropdown: Option<Id>,
    /// Arquivos para arrastar para fora da janela (a janela começa o arrasto no fim
    /// do quadro).
    pub drag_request: Option<Vec<std::path::PathBuf>>,
    /// As camadas por cima (menus, caixas de diálogo) desenhadas no quadro anterior,
    /// em pontos da janela: o mouse em cima delas não chega ao que está embaixo.
    pub overlays: Vec<Rect>,
    /// Alguma camada do quadro anterior era modal (caixa de diálogo, menu aberto):
    /// nada fora das camadas recebe o mouse.
    pub modal: bool,
    /// As camadas deste quadro (viram `overlays` e `modal` no `finish`).
    overlays_next: Vec<Rect>,
    modal_next: bool,
}

/// Resposta de um widget.
#[derive(Clone, Copy, Debug, Default)]
pub struct Response {
    pub rect: Rect,
    /// O mouse está em cima.
    pub hovered: bool,
    /// Está apertado agora.
    pub pressed: bool,
    /// Foi clicado (apertou e soltou em cima) neste quadro.
    pub clicked: bool,
    /// Foi o segundo clique rápido no mesmo widget (abrir, como no Windows).
    pub double_clicked: bool,
    /// O valor mudou (caixas de seleção, deslizantes, campos de texto).
    pub changed: bool,
}

impl Response {
    /// O botão está apertado em cima, ou foi um clique inteiro neste quadro. Para quem
    /// segue o mouse enquanto o botão está apertado (deslizante, barra de rolagem,
    /// alças de redimensionar): um clique rápido ou o toque do touchpad mandam o
    /// apertar e o soltar juntos, e só com `pressed` o clique não fazia nada.
    pub fn down_or_clicked(&self) -> bool {
        self.pressed || self.clicked
    }
}

/// Uma área de desenho com layout de cima para baixo (ou da esquerda para a direita
/// dentro de `row`).
pub struct Ui<'a> {
    /// A lista do quadro (a placa de vídeo desenha depois; decisão D23).
    pub(crate) list: &'a mut DrawList,
    /// Onde esta área começa na janela, em pixels (as áreas que rolam têm o seu).
    pub(crate) offset: (i32, i32),
    pub(crate) text: &'a mut Text,
    pub(crate) theme: &'a Theme,
    pub(crate) input: &'a Input,
    pub(crate) mem: &'a mut Memory,
    pub(crate) scale: f64,
    /// Onde esta área começa na janela (para traduzir o mouse).
    pub(crate) origin: (f32, f32),
    /// Área disponível, em coordenadas do `pm`.
    pub(crate) area: Rect,
    pub(crate) cursor: (f32, f32),
    pub(crate) horizontal: bool,
    /// Altura da linha atual dentro de `row`.
    pub(crate) row_height: f32,
    /// Conta os widgets do quadro (para os identificadores).
    pub(crate) counter: u64,
    pub(crate) id_salt: u64,
    /// Esta área é uma camada por cima (menu, caixa de diálogo): recebe o mouse mesmo
    /// com uma camada modal aberta.
    pub(crate) in_overlay: bool,
}

impl<'a> Ui<'a> {
    /// Uma área para desenhar a janela inteira.
    pub fn new(
        list: &'a mut DrawList,
        text: &'a mut Text,
        theme: &'a Theme,
        input: &'a Input,
        mem: &'a mut Memory,
        scale: f64,
    ) -> Self {
        let w = (list.width as f64 / scale) as f32;
        let h = (list.height as f64 / scale) as f32;
        mem.focus_claimed = false;
        mem.wheel_used = false;
        let area = Rect::new(0.0, 0.0, w, h);
        Ui {
            list,
            offset: (0, 0),
            text,
            theme,
            input,
            mem,
            scale,
            origin: (0.0, 0.0),
            area,
            cursor: (0.0, 0.0),
            horizontal: false,
            row_height: 0.0,
            counter: 0,
            id_salt: 0,
            in_overlay: false,
        }
    }

    /// A tecla foi apertada neste quadro (e nenhum campo de texto está com o foco,
    /// a não ser que `even_typing`).
    pub fn key_pressed(&self, key: crate::input::Key) -> bool {
        self.input.keys.contains(&key)
    }

    /// Algum campo de texto está com o foco (as teclas são dele).
    pub fn typing(&self) -> bool {
        self.mem.focused.is_some()
    }

    /// O identificador estável de um campo pelo nome (o mesmo em todo quadro).
    pub fn stable_id(&self, name: &str) -> Id {
        crate::widgets::id_from(name) ^ self.id_salt
    }

    /// Dentro de uma área com rolagem: rola (no próximo quadro) só o necessário para
    /// `rect` aparecer inteiro. Ex.: o item escolhido pelas setas do teclado.
    pub fn reveal(&mut self, rect: Rect) {
        // `area` começa `scroll` pontos antes do canto visível: tirando o canto dela,
        // sobra a posição no conteúdo (que não muda com a rolagem).
        let in_content = Rect::new(rect.x - self.area.x, rect.y - self.area.y, rect.w, rect.h);
        self.mem.reveal.insert(self.id_salt, in_content);
        self.mem.repaint = true;
    }

    /// Põe o foco do teclado no campo de texto `name` (chamar na mesma área do campo).
    pub fn focus_text(&mut self, name: &str) {
        self.mem.focused = Some(self.stable_id(name));
        // Conta como foco pedido neste quadro (o "clique fora tira o foco" não apaga).
        self.mem.focus_claimed = true;
    }

    /// O campo de texto `name` (desta área) está com o foco do teclado.
    pub fn is_focused(&self, name: &str) -> bool {
        self.mem.focused == Some(self.stable_id(name))
    }

    /// Tira o foco de qualquer campo de texto (depois do Enter, as teclas voltam a
    /// ser atalhos).
    pub fn clear_focus(&mut self) {
        self.mem.focused = None;
    }

    /// Pede outro desenho logo depois deste (o app mudou algo que já foi desenhado).
    pub fn request_repaint(&mut self) {
        self.mem.repaint = true;
    }

    /// Termina o quadro: um clique fora dos campos de texto tira o foco deles; soltar
    /// o botão esquece o widget apertado. As camadas desenhadas neste quadro passam a
    /// tapar o mouse no próximo.
    pub fn finish(self) {
        if self.input.pressed && !self.mem.focus_claimed {
            self.mem.focused = None;
        }
        if self.input.released {
            self.mem.active = None;
        }
        self.mem.overlays = std::mem::take(&mut self.mem.overlays_next);
        self.mem.modal = std::mem::take(&mut self.mem.modal_next);
    }

    /// Desenha `f` numa camada por cima de tudo (menu, caixa de diálogo), no
    /// retângulo `rect` em pontos **da janela**. Chamar depois de desenhar o resto
    /// (a lista é desenhada na ordem: o que vem depois fica por cima). Do quadro
    /// seguinte em diante, o mouse em cima da camada não chega ao que está embaixo;
    /// com `modal`, nada fora das camadas recebe o mouse (um clique fora só fecha o
    /// menu, sem apertar o botão que estava embaixo).
    pub fn overlay(&mut self, rect: Rect, modal: bool, f: impl FnOnce(&mut Ui)) {
        self.mem.overlays_next.push(rect);
        self.mem.modal_next |= modal;
        let mut child = Ui {
            list: &mut *self.list,
            offset: (0, 0),
            text: &mut *self.text,
            theme: self.theme,
            input: self.input,
            mem: &mut *self.mem,
            scale: self.scale,
            origin: (0.0, 0.0),
            area: rect,
            cursor: (rect.x, rect.y),
            horizontal: false,
            row_height: 0.0,
            counter: 0,
            id_salt: crate::widgets::id_from("overlay") ^ (rect.x as u64).wrapping_mul(7919) ^ rect.y as u64,
            in_overlay: true,
        };
        f(&mut child);
    }

    /// O tamanho da janela inteira, em pontos.
    pub fn window_size(&self) -> (f32, f32) {
        let w = (self.list.width as f64 / self.scale) as f32;
        let h = (self.list.height as f64 / self.scale) as f32;
        (w, h)
    }

    /// Copia o texto para a área de transferência (os outros apps podem colar).
    pub fn copy(&mut self, text: &str) {
        self.mem.copy_request = Some(crate::clipboard::CopyRequest::Text(text.to_string()));
    }

    /// Copia (ou recorta, `cut`) arquivos, no formato dos gerenciadores de arquivos.
    pub fn copy_files(&mut self, paths: Vec<std::path::PathBuf>, cut: bool) {
        let list = crate::file_list::FileList { paths, cut };
        self.mem.copy_request = Some(crate::clipboard::CopyRequest::Files(list));
    }

    /// Começa a arrastar arquivos para fora da janela (para outro app ou para a
    /// área de trabalho). Chamar com o botão do mouse segurado.
    pub fn start_drag_files(&mut self, paths: Vec<std::path::PathBuf>) {
        self.mem.drag_request = Some(paths);
    }

    /// Pede o texto da área de transferência: ele chega em `input().pasted` num
    /// quadro seguinte.
    pub fn request_paste(&mut self) {
        self.mem.paste_request = Some(crate::clipboard::PasteRequest::Text);
    }

    /// Pede os arquivos da área de transferência: chegam em `input().pasted_files`
    /// num quadro seguinte (nada chega se o que foi copiado não for arquivo).
    pub fn request_paste_files(&mut self) {
        self.mem.paste_request = Some(crate::clipboard::PasteRequest::Files);
    }

    /// Publica `text` como a seleção do botão do meio (chamar quando o usuário
    /// termina de selecionar). Outros apps colam com o clique do meio.
    pub fn set_primary(&mut self, text: &str) {
        self.mem.primary_request = Some(text.to_string());
    }

    /// Pede a seleção do botão do meio: chega em `input().primary_pasted` num
    /// quadro seguinte.
    pub fn request_primary_paste(&mut self) {
        self.mem.primary_paste_request = true;
    }

    /// A entrada deste quadro (teclas, mouse).
    pub fn input(&self) -> &Input {
        self.input
    }

    /// A escala da tela (2.0 = HiDPI): pixels por ponto.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// Acesso direto aos pixels e ao texto, para quem desenha sozinho (o terminal
    /// desenha a grade de caracteres célula por célula).
    pub fn canvas(&mut self) -> (&mut DrawList, &mut Text) {
        (self.list, self.text)
    }

    pub fn theme(&self) -> &Theme {
        self.theme
    }

    /// Onde o próximo widget vai ficar.
    pub fn cursor(&self) -> (f32, f32) {
        self.cursor
    }

    /// Muda onde o próximo widget vai ficar (para pôr algo por cima de outro).
    pub fn set_cursor(&mut self, x: f32, y: f32) {
        self.cursor = (x, y);
    }

    /// Largura disponível a partir do cursor.
    pub fn available_width(&self) -> f32 {
        self.area.x + self.area.w - self.cursor.0
    }

    /// Pinta o fundo inteiro da área.
    pub fn fill_background(&mut self, color: Color) {
        let r = self.area;
        self.fill(r, color);
    }

    /// Recua todo o conteúdo (margem interna).
    pub fn padding(&mut self, amount: f32) {
        self.area = Rect::new(
            self.area.x + amount,
            self.area.y + amount,
            self.area.w - 2.0 * amount,
            self.area.h - 2.0 * amount,
        );
        self.cursor = (self.area.x, self.area.y);
    }

    /// Espaço vazio.
    pub fn space(&mut self, amount: f32) {
        if self.horizontal {
            self.cursor.0 += amount;
        } else {
            self.cursor.1 += amount;
        }
    }

    /// Widgets lado a lado (da esquerda para a direita).
    pub fn row(&mut self, f: impl FnOnce(&mut Ui)) {
        let (was_horizontal, start, saved_height) = (self.horizontal, self.cursor, self.row_height);
        self.horizontal = true;
        self.row_height = 0.0;
        f(self);
        let height = self.row_height;
        self.horizontal = was_horizontal;
        self.row_height = saved_height;
        self.cursor = (start.0, start.1 + height + SPACING);
    }

    /// Reserva um retângulo de `w`×`h` (largura 0 = toda a disponível) no layout.
    /// Como `allocate`, mas sem o espaço depois: para linhas coladas umas nas outras
    /// (listas como as do Explorador).
    pub fn allocate_tight(&mut self, w: f32, h: f32) -> Rect {
        let rect = self.allocate(w, h);
        if self.horizontal {
            self.cursor.0 -= SPACING;
        } else {
            self.cursor.1 -= SPACING;
        }
        rect
    }

    pub fn allocate(&mut self, w: f32, h: f32) -> Rect {
        let w = if w <= 0.0 { self.available_width() } else { w };
        let rect = Rect::new(self.cursor.0, self.cursor.1, w, h);
        if self.horizontal {
            self.cursor.0 += w + SPACING;
            self.row_height = self.row_height.max(h);
        } else {
            self.cursor.1 += h + SPACING;
        }
        rect
    }

    /// Um identificador estável para o próximo widget (ordem + texto).
    pub fn next_id(&mut self, label: &str) -> Id {
        self.counter += 1;
        let mut hash: u64 = 1469598103934665603 ^ self.id_salt;
        for b in label.bytes() {
            hash = (hash ^ b as u64).wrapping_mul(1099511628211);
        }
        hash ^ self.counter.wrapping_mul(0x9E3779B97F4A7C15)
    }

    /// Onde está o mouse, nas coordenadas desta área. `None` fora da janela ou
    /// quando uma camada por cima (menu, caixa de diálogo) tapa esta área.
    pub fn pointer(&self) -> Option<(f32, f32)> {
        let (x, y) = self.input.pointer?;
        if !self.in_overlay {
            let under_overlay = self.mem.overlays.iter().any(|r| r.contains((x, y)));
            if self.mem.modal || under_overlay {
                return None;
            }
        }
        Some((x - self.origin.0, y - self.origin.1))
    }

    /// Onde está o mouse, mesmo com uma camada por cima (a barra de menus troca de
    /// menu com o mouse passando por cima dos títulos enquanto um está aberto).
    pub(crate) fn pointer_unblocked(&self) -> Option<(f32, f32)> {
        let (x, y) = self.input.pointer?;
        Some((x - self.origin.0, y - self.origin.1))
    }

    /// Onde está o mouse em pontos da janela (para abrir um menu de contexto lá).
    pub fn pointer_in_window(&self) -> Option<(f32, f32)> {
        self.input.pointer
    }

    /// Mouse em cima, apertado, clicado — o comportamento de qualquer botão.
    pub fn interact(&mut self, id: Id, rect: Rect) -> Response {
        let hovered = self.pointer().is_some_and(|p| rect.contains(p));
        if hovered && self.input.pressed {
            self.mem.active = Some(id);
        }
        let is_active = self.mem.active == Some(id);
        let clicked = is_active && self.input.released && hovered;
        let mut double_clicked = false;
        if clicked {
            self.mem.repaint = true;
            let now = std::time::Instant::now();
            double_clicked =
                matches!(self.mem.last_click, Some((last, when)) if last == id && now - when < DOUBLE_CLICK);
            // Depois de um duplo clique, o próximo clique começa a contagem de novo.
            self.mem.last_click = if double_clicked { None } else { Some((id, now)) };
        }
        let pressed = is_active && self.input.button_down;
        Response {
            rect,
            hovered,
            pressed,
            clicked,
            double_clicked,
            changed: false,
        }
    }

    // ---------------------------------------------------------------------
    // Desenho (pontos lógicos → pixels)
    // ---------------------------------------------------------------------

    pub(crate) fn px(&self, v: f32) -> i32 {
        (v as f64 * self.scale).round() as i32
    }

    pub fn fill(&mut self, r: Rect, color: Color) {
        let (x, y) = (self.px(r.x), self.px(r.y));
        let (w, h) = (self.px(r.x + r.w) - x, self.px(r.y + r.h) - y);
        let (ox, oy) = self.offset;
        self.list.rect(x + ox, y + oy, w, h, color);
    }

    pub fn stroke(&mut self, r: Rect, thickness: f32, color: Color) {
        let (x, y) = (self.px(r.x), self.px(r.y));
        let (w, h) = (self.px(r.x + r.w) - x, self.px(r.y + r.h) - y);
        let t = self.px(thickness).max(1);
        let (ox, oy) = self.offset;
        self.list.stroke(x + ox, y + oy, w, h, t, color);
    }

    /// Círculo cheio (ou só o contorno, com `thickness > 0`), em pontos lógicos.
    /// As formas redondas são pequenas: desenhadas numa imagenzinha que vai na lista.
    pub fn circle(&mut self, cx: f32, cy: f32, r: f32, thickness: f32, color: Color) {
        let s = self.scale as f32;
        let (left, top) = ((cx - r - 1.0) * s, (cy - r - 1.0) * s);
        let size = ((r + 1.0) * 2.0 * s).ceil() as u32 + 1;
        let image = small_image(size, size, |pm| {
            let (x, y) = (cx * s - left.floor(), cy * s - top.floor());
            if thickness > 0.0 {
                clover_draw::stroke_circle(pm, x, y, r * s, thickness * s, color);
            } else {
                clover_draw::fill_circle(pm, x, y, r * s, color);
            }
        });
        self.push_image(image, left.floor() as i32, top.floor() as i32);
    }

    /// Pílula (pontas redondas), cheia ou só o contorno, em pontos lógicos.
    pub fn pill(&mut self, r: Rect, thickness: f32, color: Color) {
        let s = self.scale as f32;
        let (left, top) = ((r.x * s).floor() - 1.0, (r.y * s).floor() - 1.0);
        let (w, h) = ((r.w * s).ceil() as u32 + 3, (r.h * s).ceil() as u32 + 3);
        let image = small_image(w, h, |pm| {
            clover_draw::pill(
                pm,
                r.x * s - left,
                r.y * s - top,
                r.w * s,
                r.h * s,
                thickness * s,
                color,
            );
        });
        self.push_image(image, left as i32, top as i32);
    }

    /// Põe uma imagem (já em pixels) na lista, com o canto em `(x, y)` pixels da área.
    pub(crate) fn push_image(&mut self, image: Option<Pixmap>, x: i32, y: i32) {
        if let Some(image) = image {
            let (ox, oy) = self.offset;
            self.list.image(x + ox, y + oy, Arc::new(image));
        }
    }

    /// Estilo de texto no tamanho `size` (pontos).
    pub(crate) fn style(&self, size: f32, color: Color) -> Style<'a> {
        Style {
            family: &self.theme.font,
            size: size * self.scale as f32,
            color,
        }
    }

    /// Largura e altura de um texto (pontos lógicos).
    pub fn measure(&mut self, text: &str, size: f32) -> (f32, f32) {
        let style = self.style(size, Color::hex(0));
        let (w, h) = self.text.measure(text, &style);
        ((w as f64 / self.scale) as f32, (h as f64 / self.scale) as f32)
    }

    /// Escreve um texto com o topo em `(x, y)`, cortado em `max_w` (pontos lógicos).
    pub fn draw_text(&mut self, text: &str, x: f32, y: f32, size: f32, color: Color, max_w: Option<f32>) {
        let style = self.style(size, color);
        let (px, py) = (self.px(x), self.px(y));
        let max = max_w.map(|m| (m as f64 * self.scale) as f32);
        let (ox, oy) = self.offset;
        self.list.text(px + ox, py + oy, text, &style, max);
    }

    /// Escreve um texto centralizado na vertical dentro de `r`, a partir de `x`.
    pub fn draw_text_in(&mut self, text: &str, r: Rect, x: f32, size: f32, color: Color) {
        let (_, h) = self.measure(text, size);
        let max = (r.x + r.w - x).max(0.0);
        self.draw_text(text, x, r.y + (r.h - h) / 2.0, size, color, Some(max));
    }
}

/// Uma imagem transparente de `w × h` pixels desenhada por `draw` (formas redondas).
fn small_image(w: u32, h: u32, draw: impl FnOnce(&mut Pixmap)) -> Option<Pixmap> {
    let mut pm = Pixmap::new(w.max(1), h.max(1))?;
    draw(&mut pm);
    Some(pm)
}
