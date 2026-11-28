//! Medidas e regras do menu Iniciar (sem desenho e sem Smithay, para testar fácil).
//!
//! ```text
//!   ┌────┬──────────────────────┬──────────────────────────┐
//!   │    │ Type to search       │  ┌──────┐┌──────┐┌──────┐ │
//!   │    ├──────────────────────┤  │ bloco││ bloco││ bloco│ │
//!   │ Us │ A                    │  └──────┘└──────┘└──────┘ │
//!   │ Do │   App              │                          │
//!   │ Pi │ B                    │                          │
//!   │ Co │   ...                │                          │
//!   │ En │                      │                          │
//!   └────┴──────────────────────┴──────────────────────────┘
//!   coluna   lista de apps (A–Z)    apps fixados (blocos)
//! ```

use clover_apps::DesktopEntry;

pub const STRIP_W: i32 = 48;
pub const LIST_W: i32 = 320;
pub const SEARCH_H: i32 = 40;
pub const ROW_H: i32 = 36;
pub const TILE: i32 = 96;
pub const TILE_GAP: i32 = 4;
pub const TILE_COLUMNS: i32 = 3;
pub const PAD: i32 = 8;
/// Largura total do menu.
pub const MENU_W: i32 = STRIP_W + LIST_W + PAD + TILE_COLUMNS * TILE + (TILE_COLUMNS - 1) * TILE_GAP + PAD;

/// Os botões da coluna da esquerda, de cima para baixo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripItem {
    User,
    Documents,
    Pictures,
    Settings,
    Power,
}

pub const STRIP_ITEMS: [StripItem; 5] = [
    StripItem::User,
    StripItem::Documents,
    StripItem::Pictures,
    StripItem::Settings,
    StripItem::Power,
];

/// A caixinha de opções aberta por um botão da coluna (como no Windows 10).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popup {
    /// O botão de usuário: configurações da conta, bloquear, sair.
    User,
    /// O botão de energia: bloquear, suspender, desligar, reiniciar, sair.
    Power,
}

/// Uma opção das caixinhas.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PopupItem {
    AccountSettings,
    Lock,
    Sleep,
    ShutDown,
    Restart,
    SignOut,
}

const USER_ITEMS: [PopupItem; 3] = [PopupItem::AccountSettings, PopupItem::Lock, PopupItem::SignOut];

const POWER_ITEMS: [PopupItem; 5] = [
    PopupItem::Lock,
    PopupItem::Sleep,
    PopupItem::ShutDown,
    PopupItem::Restart,
    PopupItem::SignOut,
];

impl PopupItem {
    pub fn label(self) -> &'static str {
        match self {
            PopupItem::AccountSettings => "Change account settings",
            PopupItem::Lock => "Lock",
            PopupItem::Sleep => "Sleep",
            PopupItem::ShutDown => "Shut down",
            PopupItem::Restart => "Restart",
            PopupItem::SignOut => "Sign out",
        }
    }
}

impl Popup {
    pub fn items(self) -> &'static [PopupItem] {
        match self {
            Popup::User => &USER_ITEMS,
            Popup::Power => &POWER_ITEMS,
        }
    }

    /// Onde a caixinha começa (à direita da coluna): a de usuário desce a partir do
    /// botão de usuário; a de energia sobe e termina no fundo do botão de energia.
    pub fn top(self, menu_h: i32) -> i32 {
        match self {
            Popup::User => strip_item_y(0, menu_h),
            Popup::Power => {
                let power_bottom = strip_item_y(STRIP_ITEMS.len() - 1, menu_h) + STRIP_W;
                power_bottom - self.items().len() as i32 * ROW_H
            }
        }
    }

    /// O botão da coluna que abre esta caixinha.
    pub fn of_strip(item: StripItem) -> Option<Popup> {
        match item {
            StripItem::User => Some(Popup::User),
            StripItem::Power => Some(Popup::Power),
            _ => None,
        }
    }
}

/// Largura das caixinhas de opções.
pub const POPUP_W: i32 = 220;

/// Uma linha da lista: a letra de um grupo ou um app (índice na lista de apps).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Header(char),
    App(usize),
}

/// A letra do grupo de um app (`#` para nomes que não começam com letra).
fn group_letter(name: &str) -> char {
    match name.chars().next() {
        Some(c) if c.is_alphabetic() => c.to_uppercase().next().unwrap_or(c),
        _ => '#',
    }
}

/// As linhas da lista. Sem busca: todos os apps em ordem alfabética, com a letra de
/// cada grupo. Com busca: só os que têm o texto no nome (sem letras de grupo).
pub fn build_rows(apps: &[DesktopEntry], search: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    let search = search.trim().to_lowercase();
    if !search.is_empty() {
        for (i, app) in apps.iter().enumerate() {
            if app.name.to_lowercase().contains(&search) {
                rows.push(Row::App(i));
            }
        }
        return rows;
    }
    let mut last_letter = None;
    for (i, app) in apps.iter().enumerate() {
        let letter = group_letter(&app.name);
        if last_letter != Some(letter) {
            rows.push(Row::Header(letter));
            last_letter = Some(letter);
        }
        rows.push(Row::App(i));
    }
    rows
}

/// A primeira linha que é um app (para o Enter abrir com a busca).
pub fn first_app_row(rows: &[Row]) -> Option<usize> {
    rows.iter().position(|r| matches!(r, Row::App(_)))
}

/// Quanto a lista pode rolar (pontos) num menu de altura `menu_h`.
pub fn max_scroll(rows: usize, menu_h: i32) -> i32 {
    (rows as i32 * ROW_H - (menu_h - SEARCH_H)).max(0)
}

/// O que há num ponto do menu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuHit {
    Strip(StripItem),
    Popup(PopupItem),
    Search,
    /// Uma linha da lista (índice em `rows`).
    Row(usize),
    /// Um bloco fixado.
    Tile(usize),
    /// Dentro do menu, mas em nada clicável.
    Inside,
    Outside,
}

/// Onde fica o botão `i` da coluna (de baixo para cima: o último fica no fundo).
pub fn strip_item_y(index: usize, menu_h: i32) -> i32 {
    let from_bottom = (STRIP_ITEMS.len() - index) as i32;
    menu_h - from_bottom * STRIP_W
}

/// Retângulo (x, y) do bloco `i`.
pub fn tile_pos(i: usize) -> (i32, i32) {
    let col = i as i32 % TILE_COLUMNS;
    let row = i as i32 / TILE_COLUMNS;
    (
        STRIP_W + LIST_W + PAD + col * (TILE + TILE_GAP),
        PAD + row * (TILE + TILE_GAP),
    )
}

/// O que há em `(x, y)` (relativo ao canto do menu, de altura `menu_h`).
pub fn hit(
    x: f64,
    y: f64,
    menu_h: i32,
    scroll: i32,
    rows: usize,
    tiles: usize,
    popup: Option<Popup>,
) -> MenuHit {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    if xi < 0 || yi < 0 || xi >= MENU_W || yi >= menu_h {
        return MenuHit::Outside;
    }
    // A caixinha aberta fica por cima da lista.
    if let Some(popup) = popup {
        let top = popup.top(menu_h);
        let items = popup.items();
        let inside_x = (STRIP_W..STRIP_W + POPUP_W).contains(&xi);
        let inside_y = (top..top + items.len() as i32 * ROW_H).contains(&yi);
        if inside_x && inside_y {
            return MenuHit::Popup(items[((yi - top) / ROW_H) as usize]);
        }
    }
    if xi < STRIP_W {
        for (i, item) in STRIP_ITEMS.iter().enumerate() {
            let top = strip_item_y(i, menu_h);
            if (top..top + STRIP_W).contains(&yi) {
                return MenuHit::Strip(*item);
            }
        }
        return MenuHit::Inside;
    }
    if xi < STRIP_W + LIST_W {
        if yi < SEARCH_H {
            return MenuHit::Search;
        }
        let index = ((yi - SEARCH_H + scroll) / ROW_H) as usize;
        return if index < rows {
            MenuHit::Row(index)
        } else {
            MenuHit::Inside
        };
    }
    for i in 0..tiles {
        let (tx, ty) = tile_pos(i);
        if (tx..tx + TILE).contains(&xi) && (ty..ty + TILE).contains(&yi) {
            return MenuHit::Tile(i);
        }
    }
    MenuHit::Inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str) -> DesktopEntry {
        DesktopEntry {
            name: name.into(),
            exec: name.to_lowercase(),
            ..Default::default()
        }
    }

    #[test]
    fn rows_with_letters() {
        let apps = [app("Atom"), app("Audacity"), app("Blender"), app("7-Zip")];
        // `desktop_entries` já vem em ordem; aqui a ordem dada é mantida.
        let rows = build_rows(&apps, "");
        assert_eq!(
            rows,
            vec![
                Row::Header('A'),
                Row::App(0),
                Row::App(1),
                Row::Header('B'),
                Row::App(2),
                Row::Header('#'),
                Row::App(3)
            ]
        );
        assert_eq!(first_app_row(&rows), Some(1));
    }

    #[test]
    fn search_filters() {
        let apps = [app("Atom"), app("Audacity"), app("Blender")];
        assert_eq!(build_rows(&apps, "aud"), vec![Row::App(1)]);
        assert_eq!(build_rows(&apps, "  BLE "), vec![Row::App(2)]);
        assert!(build_rows(&apps, "zzz").is_empty());
        assert_eq!(first_app_row(&[]), None);
    }

    #[test]
    fn hits() {
        let h = 640;
        assert_eq!(MENU_W, 680);
        // Coluna: energia no fundo, configurações acima.
        assert_eq!(
            hit(20.0, 630.0, h, 0, 10, 3, None),
            MenuHit::Strip(StripItem::Power)
        );
        assert_eq!(
            hit(20.0, 580.0, h, 0, 10, 3, None),
            MenuHit::Strip(StripItem::Settings)
        );
        assert_eq!(hit(20.0, 100.0, h, 0, 10, 3, None), MenuHit::Inside);
        // Busca e linhas (com rolagem).
        assert_eq!(hit(100.0, 10.0, h, 0, 10, 3, None), MenuHit::Search);
        assert_eq!(hit(100.0, 45.0, h, 0, 10, 3, None), MenuHit::Row(0));
        assert_eq!(hit(100.0, 45.0, h, 72, 10, 3, None), MenuHit::Row(2));
        assert_eq!(hit(100.0, 600.0, h, 0, 3, 3, None), MenuHit::Inside);
        // Blocos: o primeiro em (376, 8), o quarto na segunda linha.
        assert_eq!(tile_pos(0), (376, 8));
        assert_eq!(hit(380.0, 10.0, h, 0, 10, 4, None), MenuHit::Tile(0));
        assert_eq!(hit(380.0, 110.0, h, 0, 10, 4, None), MenuHit::Tile(3));
        assert_eq!(hit(380.0, 110.0, h, 0, 10, 3, None), MenuHit::Inside);
        // Energia aberta: as opções ficam por cima da lista.
        let top = Popup::Power.top(h);
        let power = Some(Popup::Power);
        assert_eq!(
            hit(100.0, (top + 5) as f64, h, 0, 30, 3, power),
            MenuHit::Popup(PopupItem::Lock)
        );
        assert_eq!(
            hit(100.0, (top + 4 * ROW_H + 5) as f64, h, 0, 30, 3, power),
            MenuHit::Popup(PopupItem::SignOut)
        );
        // Usuário aberto: desce a partir do botão de usuário.
        let top = Popup::User.top(h);
        assert_eq!(top, strip_item_y(0, h));
        let user = Some(Popup::User);
        assert_eq!(
            hit(100.0, (top + 5) as f64, h, 0, 30, 3, user),
            MenuHit::Popup(PopupItem::AccountSettings)
        );
        assert_eq!(
            hit(100.0, (top + 2 * ROW_H + 5) as f64, h, 0, 30, 3, user),
            MenuHit::Popup(PopupItem::SignOut)
        );
        assert_eq!(Popup::of_strip(StripItem::Documents), None);
        // Fora.
        assert_eq!(hit(-1.0, 10.0, h, 0, 10, 3, None), MenuHit::Outside);
        assert_eq!(hit(700.0, 10.0, h, 0, 10, 3, None), MenuHit::Outside);
    }

    #[test]
    fn scrolling() {
        assert_eq!(max_scroll(10, 640), 0);
        assert_eq!(max_scroll(30, 640), 30 * 36 - 600);
    }
}
