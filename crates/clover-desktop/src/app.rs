//! O estado da área de trabalho (`Desktop`): os ícones, onde cada um está, a seleção,
//! o que está acontecendo agora (arrastar, renomear, um menu ou uma caixa aberta) e o
//! quadro (`App::ui`), que chama as outras partes na ordem.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use clover_config::{Color, Config, PanelPosition, Theme};
use clover_files::icons::Icons;
use clover_files::ops::Job;
use clover_files::selection::Selection;
use clover_files::thumbs::Thumbnails;
use clover_files::undo::UndoStep;
use clover_ui::{App, MenuState, Rect, Ui, Waker};

use crate::dialogs::Dialog;
use crate::grid::{Grid, IconSize, SortBy, place, sorted_order};
use crate::items::{Item, desktop_dir, read_items};
use crate::positions::{self, Positions, Spot};
use crate::rename::Rename;

/// De quanto em quanto tempo olhar se a pasta ou a configuração mudaram.
const CHECK_EVERY: Duration = Duration::from_secs(1);

/// Um botão apertado em cima de um ícone: pode virar um arrastar.
pub struct Press {
    pub key: String,
    pub at: (f32, f32),
    /// O ícone já estava escolhido (soltar sem arrastar escolhe só ele).
    pub was_selected: bool,
}

/// Ícones sendo arrastados (pelo arrastar e soltar do Wayland, que também leva os
/// arquivos para outras janelas).
pub struct Drag {
    pub keys: Vec<String>,
    pub paths: Vec<PathBuf>,
    /// Onde o arrasto começou (para mover os ícones pela mesma distância).
    pub start: (f32, f32),
}

/// O retângulo de seleção: onde começou e o que estava escolhido antes (com Ctrl,
/// ele soma).
pub struct Rubber {
    pub start: (f32, f32),
    pub before: Selection,
}

/// Um colar (ou soltar de outro app) em andamento. `at`: onde pôr os ícones novos.
pub struct PendingJob {
    pub job: Job,
    pub at: Option<(f32, f32)>,
}

/// O que o menu aberto mostra (para saber a que os comandos se referem).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MenuTarget {
    Empty,
    Items,
}

pub struct Desktop {
    /// Só o monitor principal mostra os ícones.
    pub primary: bool,
    pub home: PathBuf,
    /// A pasta Desktop e a da lixeira (`Trash`; os arquivos ficam em `Trash/files`).
    pub dir: PathBuf,
    pub trash: PathBuf,
    pub config: Config,
    pub config_path: Option<PathBuf>,
    pub positions_path: Option<PathBuf>,

    pub items: Vec<Item>,
    /// O lugar de cada ícone (mesma ordem de `items`).
    pub spots: Vec<Spot>,
    pub positions: Positions,
    /// O que está gravado no arquivo agora (para só gravar quando mudar).
    saved_positions: Positions,
    pub grid: Grid,
    /// A área livre do monitor (fora do painel).
    pub area: Rect,

    pub selection: Selection,
    pub press: Option<Press>,
    pub drag: Option<Drag>,
    pub rubber: Option<Rubber>,
    /// O último clique num ícone (para o duplo clique).
    pub last_click: Option<(String, Instant)>,
    pub rename: Option<Rename>,
    /// Os arquivos recortados (Ctrl+X): aparecem mais escuros até colar.
    pub cut: Vec<PathBuf>,
    pub undo: Vec<UndoStep>,
    pub jobs: Vec<PendingJob>,

    pub menu: MenuState,
    pub menu_target: MenuTarget,
    /// Onde o menu abriu (New > Folder põe a pasta lá).
    pub menu_at: (f32, f32),
    pub dialog: Option<Dialog>,

    pub icons: Icons,
    pub thumbs: Thumbnails,
    pub waker: Option<Waker>,
    /// Para saber quando reler: a data da pasta e da lixeira, e a da configuração.
    folder_stamp: (Option<SystemTime>, Option<SystemTime>),
    config_stamp: (Option<SystemTime>, Option<SystemTime>),
    last_check: Instant,
    /// Algo mudou por fora (a pasta, um trabalho terminou): desenhar de novo.
    pub changed: bool,
}

/// A data de modificação de um arquivo ou pasta.
fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

/// A pasta pessoal (`$HOME`).
fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

/// A parte do monitor sem o painel (os ícones não ficam embaixo dele).
pub fn free_area(screen: Rect, panel: &clover_config::Panel) -> Rect {
    if !panel.enabled {
        return screen;
    }
    let size = panel.height.max(0) as f32;
    match panel.position {
        PanelPosition::Bottom => Rect::new(screen.x, screen.y, screen.w, screen.h - size),
        PanelPosition::Top => Rect::new(screen.x, screen.y + size, screen.w, screen.h - size),
        PanelPosition::Left => Rect::new(screen.x + size, screen.y, screen.w - size, screen.h),
        PanelPosition::Right => Rect::new(screen.x, screen.y, screen.w - size, screen.h),
    }
}

impl Desktop {
    pub fn new(primary: bool) -> Desktop {
        let home = home_dir();
        let config = Config::load();
        let dir = desktop_dir(&home);
        let positions_path = positions::positions_path();
        let positions = positions_path.as_deref().map(positions::load).unwrap_or_default();
        let icon_size = IconSize::from_name(&config.desktop.icon_size);
        let mut desktop = Desktop {
            primary,
            home,
            dir,
            trash: clover_files::trash::trash_dir(),
            icons: Icons::new(config.theme.icon_theme.clone()),
            config,
            config_path: Config::default_path(),
            positions_path,
            items: Vec::new(),
            spots: Vec::new(),
            saved_positions: positions.clone(),
            positions,
            grid: Grid::new(Rect::new(0.0, 0.0, 800.0, 600.0), icon_size),
            area: Rect::new(0.0, 0.0, 800.0, 600.0),
            selection: Selection::default(),
            press: None,
            drag: None,
            rubber: None,
            last_click: None,
            rename: None,
            cut: Vec::new(),
            undo: Vec::new(),
            jobs: Vec::new(),
            menu: MenuState::default(),
            menu_target: MenuTarget::Empty,
            menu_at: (0.0, 0.0),
            dialog: None,
            thumbs: Thumbnails::new(),
            waker: None,
            folder_stamp: (None, None),
            config_stamp: (None, None),
            last_check: Instant::now(),
            changed: true,
        };
        desktop.config_stamp = desktop.config_stamps();
        desktop.reload();
        desktop
    }

    /// A pasta `Trash/files` (o que aparece ao abrir o Trash).
    pub fn trash_files(&self) -> PathBuf {
        self.trash.join("files")
    }

    pub fn icon_size(&self) -> IconSize {
        IconSize::from_name(&self.config.desktop.icon_size)
    }

    /// Relê a pasta e põe os ícones na grade.
    pub fn reload(&mut self) {
        self.folder_stamp = (modified(&self.dir), modified(&self.trash_files()));
        let show_trash = self.config.desktop.show_trash;
        self.items = read_items(&self.dir, show_trash, &self.trash_files());
        // A seleção e os recortados só ficam com o que ainda existe.
        let keys: Vec<String> = self.items.iter().map(|i| i.key.clone()).collect();
        self.selection.keep_only(&keys);
        self.cut.retain(|path| path.exists());
        self.layout();
    }

    /// Põe cada ícone no seu lugar: na ordem de `sort_by`, os que têm lugar guardado
    /// ficam lá, os outros na primeira célula livre. Depois guarda os lugares de todos
    /// (assim um arquivo novo não empurra os outros).
    pub fn layout(&mut self) {
        self.grid = Grid::new(self.area, self.icon_size());
        let sort_by = SortBy::from_name(&self.config.desktop.sort_by);
        let keys: Vec<_> = self.items.iter().map(Item::sort_key).collect();
        let order = sorted_order(&keys, sort_by);
        self.items = order.iter().map(|&i| self.items[i].clone()).collect();
        let names: Vec<String> = self.items.iter().map(|i| i.key.clone()).collect();
        let auto_arrange = self.config.desktop.auto_arrange;
        let saved = if auto_arrange {
            Positions::new()
        } else {
            self.positions.clone()
        };
        self.spots = place(&names, &saved, &self.grid);
        if !auto_arrange {
            self.remember_spots();
        }
    }

    /// Guarda o lugar de cada ícone no arquivo (só se mudou).
    pub fn remember_spots(&mut self) {
        let mut now = Positions::new();
        for (item, spot) in self.items.iter().zip(&self.spots) {
            now.insert(item.key.clone(), *spot);
        }
        self.positions = now;
        if self.positions == self.saved_positions {
            return;
        }
        self.saved_positions = self.positions.clone();
        if let Some(path) = &self.positions_path
            && let Err(e) = positions::save(path, &self.positions)
        {
            eprintln!("clover-desktop: can't save {}: {e}", path.display());
        }
    }

    /// O retângulo de cada ícone na tela, com a chave (vazio com os ícones escondidos).
    pub fn places(&self) -> Vec<(String, Rect)> {
        if !self.config.desktop.show_icons {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.items.len());
        for (item, spot) in self.items.iter().zip(&self.spots) {
            let rect = match spot {
                Spot::Cell(cell) => self.grid.cell_rect(*cell),
                Spot::Point(x, y) => Rect::new(*x, *y, self.grid.cell_w, self.grid.cell_h),
            };
            out.push((item.key.clone(), rect));
        }
        out
    }

    pub fn item(&self, key: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.key == key)
    }

    /// Os itens escolhidos, na ordem da grade.
    pub fn selected_items(&self) -> Vec<Item> {
        self.items
            .iter()
            .filter(|i| self.selection.contains(&i.key))
            .cloned()
            .collect()
    }

    /// Os arquivos escolhidos (sem o Trash, que não é um arquivo da pasta).
    pub fn selected_paths(&self) -> Vec<PathBuf> {
        self.selected_items()
            .into_iter()
            .filter(|i| !i.is_trash())
            .map(|i| i.path)
            .collect()
    }

    /// A cor de fundo de um ícone escolhido: o destaque do tema, mais escuro (sólido,
    /// sem transparência: D7).
    pub fn selection_color(theme: &Theme) -> Color {
        let accent = theme.colors.accent;
        let darker = |v: u8| (v as f32 * 0.55) as u8;
        Color::rgb(darker(accent.r), darker(accent.g), darker(accent.b))
    }

    /// As datas do `config.lua` e do `settings.lua`.
    fn config_stamps(&self) -> (Option<SystemTime>, Option<SystemTime>) {
        let Some(config) = &self.config_path else {
            return (None, None);
        };
        let settings = clover_config::settings::settings_path(config);
        (modified(config), modified(&settings))
    }

    /// Relê a configuração (depois de gravar uma opção, ou se o arquivo mudou).
    pub fn reload_config(&mut self) {
        self.config = Config::load();
        self.config_stamp = self.config_stamps();
        self.reload();
        self.changed = true;
    }

    /// A cada segundo: a pasta, a lixeira ou a configuração mudaram?
    fn check_for_changes(&mut self) {
        if self.last_check.elapsed() < CHECK_EVERY {
            return;
        }
        self.last_check = Instant::now();
        if self.config_stamps() != self.config_stamp {
            self.reload_config();
        }
        let folder_now = (modified(&self.dir), modified(&self.trash_files()));
        if folder_now != self.folder_stamp {
            self.reload();
            self.changed = true;
        }
    }

    /// A área livre mudou (outro tamanho de monitor, o painel mudou): refaz a grade.
    fn update_area(&mut self, screen: Rect) {
        let area = free_area(screen, &self.config.panel);
        if area != self.area {
            self.area = area;
            self.layout();
        }
    }
}

impl App for Desktop {
    fn title(&self) -> String {
        "Desktop".into()
    }

    fn app_id(&self) -> String {
        "clover-desktop".into()
    }

    /// Sem fundo: o papel de parede do compositor aparece onde não há ícone.
    fn clear_color(&self, _theme: &Theme) -> Option<Color> {
        None
    }

    fn set_waker(&mut self, waker: Waker) {
        self.thumbs.start(waker.clone());
        self.waker = Some(waker);
    }

    fn tick(&mut self) -> bool {
        self.check_for_changes();
        if self.thumbs.collect() {
            self.changed = true;
        }
        self.finish_jobs();
        std::mem::take(&mut self.changed)
    }

    fn ui(&mut self, ui: &mut Ui) {
        self.update_area(ui.area_rect());
        // Os outros monitores só mostram o papel de parede (como no Windows).
        if !self.primary {
            return;
        }
        self.receive_files(ui);
        let places = self.places();
        self.mouse(ui, &places);
        self.keyboard(ui, &places);
        // O mouse e o teclado podem ter mudado os lugares (arrastar, renomear).
        let places = self.places();
        self.draw(ui, &places);
        self.dialogs(ui);
        if let Some(id) = self.menu.show(ui) {
            self.command(ui, &id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn area_livre_sem_o_painel() {
        let screen = Rect::new(0.0, 0.0, 1280.0, 800.0);
        let mut panel = clover_config::Panel {
            height: 40,
            position: PanelPosition::Bottom,
            ..Default::default()
        };
        assert_eq!(free_area(screen, &panel), Rect::new(0.0, 0.0, 1280.0, 760.0));
        panel.position = PanelPosition::Top;
        assert_eq!(free_area(screen, &panel), Rect::new(0.0, 40.0, 1280.0, 760.0));
        panel.position = PanelPosition::Left;
        assert_eq!(free_area(screen, &panel), Rect::new(40.0, 0.0, 1240.0, 800.0));
        panel.enabled = false;
        assert_eq!(free_area(screen, &panel), screen);
    }
}
