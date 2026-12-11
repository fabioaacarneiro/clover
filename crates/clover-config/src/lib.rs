//! Configuração do clover: `~/.config/clover/config.lua` (regra 14 do CONTEXT).
//!
//! O arquivo é um script Lua que **retorna uma tabela**. Tudo o que faltar na tabela
//! vem dos padrões ([`Config::default`]). Um erro no arquivo nunca derruba o clover:
//! ele usa os padrões e guarda a mensagem em [`Config::errors`].

mod color;
mod keymap;
mod keys;
pub mod outputs_info;
pub mod settings;
pub mod terminal;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mlua::{Lua, LuaSerdeExt, Value};
use serde::Deserialize;

pub use color::Color;
pub use keymap::{KeySet, Keys, check_binding};
pub use keys::{
    Action, Combo, Dir, KeyMode, Layout, MediaArg, ModeArg, Mods, Resize, ScreenshotArg, Split, StepArg,
    VolumeArg,
};

use keymap::KeysRaw;

/// Todas as opções com os valores padrão (escrito como `config-reference.lua`, só
/// para consulta).
pub const REFERENCE_CONFIG_LUA: &str = include_str!("config_reference.lua");

/// O `config.lua` inicial do usuário: quase vazio, com exemplos comentados (o que não
/// estiver nele usa o padrão ou a escolha das Configurações).
pub const USER_CONFIG_TEMPLATE: &str = include_str!("user_template.lua");

/// Junta duas tabelas: a segunda vence. Tabelas com nomes são juntadas por dentro;
/// listas (e tabelas vazias) substituem.
const MERGE_LUA: &str = r#"
local function merge(base, over)
  for key, value in pairs(over) do
    local both_maps = type(value) == "table" and type(base[key]) == "table"
      and #value == 0 and next(value) ~= nil
    if both_maps then
      merge(base[key], value)
    else
      base[key] = value
    end
  end
  return base
end
return merge
"#;

/// Modo do gerenciador de janelas.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WmMode {
    /// Janelas soltas, como no Windows 10.
    #[default]
    Float,
    /// Janelas lado a lado, como no i3.
    Tiling,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct General {
    /// Modo ao iniciar.
    pub mode: WmMode,
    /// Tecla modificadora principal (`Mod`/`$mod` nos atalhos).
    #[serde(rename = "mod")]
    pub mod_key: String,
    /// Terminal (`$terminal` nos atalhos). `auto` = o primeiro instalado de uma lista.
    pub terminal: String,
    /// Gerenciador de arquivos (`$file_manager`).
    pub file_manager: String,
    /// Apps X11 pelo `xwayland-satellite` (se estiver instalado).
    pub xwayland: bool,
    /// Colar com o botão do meio o texto selecionado (a "seleção primária" do Linux).
    pub primary_selection: bool,
    /// Os apps podem capturar a tela (`grim`, OBS, compartilhar a tela no navegador).
    /// As teclas de print do clover funcionam sempre.
    pub screen_capture: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            mode: WmMode::Float,
            mod_key: "Mod4".into(),
            terminal: "auto".into(),
            file_manager: "clover-files".into(),
            xwayland: true,
            primary_selection: true,
            screen_capture: true,
        }
    }
}

/// Cores. Os padrões imitam o Windows 10 escuro com os efeitos visuais desligados.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub accent: Color,
    pub desktop: Color,
    pub titlebar_active: Color,
    pub titlebar_inactive: Color,
    pub title_text_active: Color,
    pub title_text_inactive: Color,
    pub button_hover: Color,
    pub button_pressed: Color,
    pub close_hover: Color,
    pub close_pressed: Color,
    pub border_active: Color,
    pub border_inactive: Color,
    pub tiling_focused: Color,
    pub tiling_unfocused: Color,
    pub panel: Color,
    pub panel_text: Color,
    pub panel_hover: Color,
    pub menu: Color,
    pub menu_text: Color,
    pub menu_hover: Color,
    /// Fundo das janelas dos apps do clover (Configurações, arquivos...).
    pub window: Color,
    pub window_text: Color,
    /// Texto apagado (descrições, dicas).
    pub text_dim: Color,
    /// Botões, campos e trilhos.
    pub control: Color,
    pub control_hover: Color,
    pub control_pressed: Color,
    pub control_border: Color,
    /// Botão do painel de uma janela que pede atenção (o laranja do Windows 10).
    pub attention: Color,
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            accent: Color::hex(0x0078D7),
            desktop: Color::hex(0x0063B1),
            titlebar_active: Color::hex(0x000000),
            titlebar_inactive: Color::hex(0x2B2B2B),
            title_text_active: Color::hex(0xFFFFFF),
            title_text_inactive: Color::hex(0x999999),
            button_hover: Color::hex(0x1A1A1A),
            button_pressed: Color::hex(0x333333),
            close_hover: Color::hex(0xE81123),
            close_pressed: Color::hex(0xF1707A),
            border_active: Color::hex(0x474747),
            border_inactive: Color::hex(0x2B2B2B),
            tiling_focused: Color::hex(0x0078D7),
            tiling_unfocused: Color::hex(0x2B2B2B),
            panel: Color::hex(0x101010),
            panel_text: Color::hex(0xFFFFFF),
            panel_hover: Color::hex(0x2B2B2B),
            menu: Color::hex(0x1F1F1F),
            menu_text: Color::hex(0xFFFFFF),
            menu_hover: Color::hex(0x3D3D3D),
            window: Color::hex(0x000000),
            window_text: Color::hex(0xFFFFFF),
            text_dim: Color::hex(0x999999),
            control: Color::hex(0x333333),
            control_hover: Color::hex(0x454545),
            control_pressed: Color::hex(0x666666),
            control_border: Color::hex(0x999999),
            attention: Color::hex(0xCA5010),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// Família da fonte (a sans do sistema por padrão: nada de fontes da Microsoft).
    pub font: String,
    /// Tema de ícones (`Win11-dark`, instalado pelo `tools/install.sh`; ou `Adwaita`,
    /// `breeze`...); vazio = só o `hicolor`. Sem o tema, os ícones desenhados por código.
    pub icon_theme: String,
    /// Tamanho da fonte da interface, em pixels lógicos.
    pub font_size: f32,
    /// Altura da barra de título.
    pub title_height: i32,
    /// Largura de cada botão da barra de título (minimizar, maximizar, fechar).
    pub button_width: i32,
    /// Borda visível das janelas.
    pub border_width: i32,
    /// Faixa invisível em volta da janela onde dá para redimensionar.
    pub resize_margin: i32,
    pub colors: Colors,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            font: "sans-serif".into(),
            icon_theme: "Win11-dark".into(),
            font_size: 12.0,
            title_height: 30,
            button_width: 46,
            border_width: 1,
            resize_margin: 6,
            colors: Colors::default(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tiling {
    /// Layout de um container novo: `splith`, `splitv`, `stacking`, `tabbed`.
    pub default_layout: String,
    pub border_width: i32,
    pub gaps_inner: i32,
    pub gaps_outer: i32,
    /// O foco segue o mouse (padrão do i3).
    pub focus_follows_mouse: bool,
    /// Barra de título nas janelas lado a lado (o i3 usa `normal`; `false` esconde).
    pub titlebars: bool,
    /// Altura das barras de título e das abas no tiling (mais baixas que as do float).
    pub title_height: i32,
}

impl Default for Tiling {
    fn default() -> Self {
        Self {
            default_layout: "splith".into(),
            border_width: 2,
            gaps_inner: 0,
            gaps_outer: 0,
            focus_follows_mouse: true,
            titlebars: true,
            title_height: 24,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Float {
    pub focus_follows_mouse: bool,
    /// Arrastar até a borda da tela encaixa a janela (Aero Snap, sem efeitos).
    pub snap: bool,
}

impl Default for Float {
    fn default() -> Self {
        Self {
            focus_follows_mouse: false,
            snap: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Keyboard {
    pub layout: String,
    pub variant: String,
    pub model: String,
    pub options: String,
    /// Espera antes de repetir, em ms.
    pub repeat_delay: i32,
    /// Repetições por segundo.
    pub repeat_rate: i32,
    pub numlock: bool,
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            layout: "us".into(),
            variant: String::new(),
            model: String::new(),
            options: String::new(),
            repeat_delay: 500,
            repeat_rate: 30,
            numlock: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Pointer {
    /// Velocidade, de -1.0 a 1.0.
    pub speed: f64,
    pub natural_scroll: bool,
    pub left_handed: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Touchpad {
    pub speed: f64,
    pub natural_scroll: bool,
    pub tap_to_click: bool,
    pub disable_while_typing: bool,
}

impl Default for Touchpad {
    fn default() -> Self {
        Self {
            speed: 0.0,
            natural_scroll: true,
            tap_to_click: true,
            disable_while_typing: true,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Input {
    pub keyboard: Keyboard,
    pub mouse: Pointer,
    pub touchpad: Touchpad,
}

/// Um monitor (pelo nome do conector: `HDMI-A-1`, `eDP-1`...).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct OutputConfig {
    pub enabled: bool,
    /// `1920x1080` ou `1920x1080@60`; vazio = o preferido do monitor.
    pub mode: String,
    pub scale: f64,
    /// Posição `{x, y}`; vazio = ao lado do anterior.
    pub position: Option<[i32; 2]>,
    pub primary: bool,
}

impl Default for OutputConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            mode: String::new(),
            scale: 1.0,
            position: None,
            primary: false,
        }
    }
}

/// Tempos de inatividade na tomada, em minutos (0 = "Never"). Os da bateria ficam em
/// [`OnBattery`]: dois tipos para cada um ter os próprios padrões quando o usuário
/// escreve só um dos dois números.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct PluggedIn {
    /// Apagar os monitores depois de tantos minutos parado.
    pub screen_off: i32,
    /// Suspender o computador depois de tantos minutos parado.
    pub sleep: i32,
}

impl Default for PluggedIn {
    fn default() -> Self {
        Self {
            screen_off: 10,
            sleep: 30,
        }
    }
}

/// Tempos de inatividade na bateria, em minutos (0 = "Never").
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct OnBattery {
    pub screen_off: i32,
    pub sleep: i32,
}

impl Default for OnBattery {
    fn default() -> Self {
        Self {
            screen_off: 5,
            sleep: 15,
        }
    }
}

/// Energia: os tempos da tomada e da bateria (System > Power & sleep).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Power {
    pub plugged_in: PluggedIn,
    pub on_battery: OnBattery,
}

/// Os prazos que valem agora, em minutos (0 = "Never").
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IdleTimes {
    pub screen_off: u32,
    pub sleep: u32,
}

impl Power {
    /// Os prazos da tomada ou da bateria; números negativos valem 0 ("Never").
    pub fn times(&self, on_battery: bool) -> IdleTimes {
        let (screen_off, sleep) = if on_battery {
            (self.on_battery.screen_off, self.on_battery.sleep)
        } else {
            (self.plugged_in.screen_off, self.plugged_in.sleep)
        };
        IdleTimes {
            screen_off: screen_off.max(0) as u32,
            sleep: sleep.max(0) as u32,
        }
    }
}

/// Como a imagem ocupa a tela.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Fit {
    /// Cobre a tela inteira, cortando o que sobrar (o "Preencher" do Windows).
    #[default]
    Fill,
    /// Cabe inteira na tela, com faixas da cor de fundo (o "Ajustar").
    Fit,
    /// Deforma para ocupar exatamente a tela (o "Esticar").
    Stretch,
    /// No tamanho original, no meio (o "Centralizar").
    Center,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WallpaperMode {
    /// A mesma imagem em todos os monitores.
    #[default]
    Same,
    /// Uma imagem por monitor (`outputs`).
    PerOutput,
    /// Uma imagem só cobrindo todos os monitores (panorâmico).
    Span,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct WallpaperEntry {
    pub path: String,
    pub fit: Option<Fit>,
}

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Wallpaper {
    pub mode: WallpaperMode,
    /// Imagem (modos `same` e `span`). Vazio = só a cor `theme.colors.desktop`.
    pub path: String,
    pub fit: Fit,
    /// Modo `per_output`: imagem de cada monitor.
    pub outputs: BTreeMap<String, WallpaperEntry>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PanelPosition {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Panel {
    pub enabled: bool,
    pub position: PanelPosition,
    pub height: i32,
    /// Itens de cada área: `start`, `search`, `tasks`, `tray`, `network`, `bluetooth`,
    /// `volume`, `battery`, `clock`, `notifications`, `show_desktop`, `spacer`.
    pub left: Vec<String>,
    pub center: Vec<String>,
    pub right: Vec<String>,
    /// Formato do relógio (strftime).
    pub clock_format: String,
    pub date_format: String,
    /// Primeiro dia da semana no calendário do relógio: `sunday` ou `monday`.
    pub calendar_week_start: String,
    /// Os ícones dos apps (bandeja) ficam atrás da seta "^", menos os fixados.
    pub tray_overflow: bool,
    /// Os ids (StatusNotifierItem) dos ícones que ficam no painel, fora da seta.
    pub tray_pinned: Vec<String>,
}

impl Default for Panel {
    fn default() -> Self {
        let v = |items: &[&str]| items.iter().map(|s| s.to_string()).collect();
        Self {
            enabled: true,
            position: PanelPosition::Bottom,
            height: 40,
            left: v(&["start", "search", "tasks"]),
            center: Vec::new(),
            right: v(&[
                "tray",
                "network",
                "bluetooth",
                "volume",
                "battery",
                "clock",
                "notifications",
                "show_desktop",
            ]),
            clock_format: "%H:%M".into(),
            date_format: "%d/%m/%Y".into(),
            calendar_week_start: "sunday".into(),
            tray_overflow: true,
            tray_pinned: Vec::new(),
        }
    }
}

/// O terminal a usar: o configurado, ou (`auto`) o primeiro instalado de uma lista.
pub fn resolve_terminal(configured: &str) -> String {
    if configured != "auto" {
        return configured.to_string();
    }
    const CANDIDATES: &[&str] = &[
        "clover-terminal",
        "foot",
        "alacritty",
        "kitty",
        "wezterm",
        "ghostty",
        "gnome-terminal",
        "konsole",
        "xfce4-terminal",
        "xterm",
    ];
    let path = std::env::var_os("PATH").unwrap_or_default();
    for name in CANDIDATES {
        if std::env::split_paths(&path).any(|dir| dir.join(name).is_file()) {
            return name.to_string();
        }
    }
    "xterm".into()
}

/// Programa e argumentos para rodar `command` (pelo `sh`) dentro de `terminal`.
/// Cada terminal recebe o comando de um jeito (`-e`, `--` ou direto).
pub fn terminal_command(terminal: &str, command: &str) -> Vec<String> {
    let program = terminal.split_whitespace().next().unwrap_or("xterm").to_string();
    let base = std::path::Path::new(&program)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("")
        .to_string();
    let mut args = vec![program];
    match base.as_str() {
        "foot" | "kitty" => {}
        "gnome-terminal" | "ghostty" => args.push("--".into()),
        "wezterm" => {
            args.push("start".into());
            args.push("--".into());
        }
        _ => args.push("-e".into()),
    }
    args.extend(["sh".to_string(), "-c".to_string(), command.to_string()]);
    args
}

/// O menu Iniciar.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct StartMenu {
    /// Apps fixados como blocos à direita (pelo nome do `.desktop`, ex.: `org.kde.konsole`).
    /// Os que não estiverem instalados são pulados.
    pub pinned: Vec<String>,
    /// Altura máxima do menu (o menu nunca passa da área útil).
    pub height: i32,
}

impl Default for StartMenu {
    fn default() -> Self {
        let v = |items: &[&str]| items.iter().map(|s| s.to_string()).collect();
        Self {
            pinned: v(&[
                "clover-terminal",
                "firefox-esr",
                "firefox",
                "clover-files",
                "clover-settings",
            ]),
            height: 640,
        }
    }
}

/// O gerenciador de arquivos (`clover-files`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Files {
    /// Onde a janela abre sem pasta dada: `"this_pc"` (os discos) ou `"home"`.
    pub start: String,
    /// Mostrar os arquivos ocultos (os que começam com ponto).
    pub show_hidden: bool,
    /// Abrir com as abas da última vez (sem pasta dada na linha de comando).
    pub restore_tabs: bool,
    /// As partes da janela (menu View; o gerenciador grava aqui o que for mudado).
    pub toolbar: bool,
    pub address_bar: bool,
    pub folders: bool,
    pub display_window: bool,
    pub status_bar: bool,
    /// As barras de favoritos, de discos e de programas (embaixo do endereço).
    pub bookmarks_bar: bool,
    pub drives_bar: bool,
    pub application_bar: bool,
    /// Cores por regra: `"*.rs;*.toml = #DEA584"`, `"*.sh [executable] = #6BCB77"`.
    pub color_rules: Vec<String>,
}

impl Default for Files {
    fn default() -> Self {
        Self {
            start: "this_pc".into(),
            show_hidden: false,
            restore_tabs: true,
            toolbar: true,
            address_bar: true,
            folders: true,
            display_window: true,
            status_bar: true,
            bookmarks_bar: false,
            drives_bar: false,
            application_bar: false,
            color_rules: Vec::new(),
        }
    }
}

/// As notificações (avisos no canto e a Central de Ações).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Notifications {
    /// Segundos que um aviso fica na tela (quando o app não diz).
    pub timeout: u32,
    /// Focus assist: as notificações vão direto para a Central, sem aviso.
    pub focus_assist: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            timeout: 5,
            focus_assist: false,
        }
    }
}

/// A área de trabalho (`clover-desktop`, decisão D27): os ícones da pasta Desktop.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Desktop {
    /// Iniciar o `clover-desktop` (um por monitor). `false`: só o papel de parede.
    pub icons: bool,
    /// Mostrar os ícones (View > Show desktop icons).
    pub show_icons: bool,
    /// `"large"`, `"medium"` ou `"small"`.
    pub icon_size: String,
    /// Os ícones sempre em ordem (`sort_by`), sem posições livres.
    pub auto_arrange: bool,
    /// Soltar um ícone o leva à célula mais perto da grade.
    pub align_to_grid: bool,
    /// `"name"`, `"size"`, `"type"` ou `"modified"`.
    pub sort_by: String,
    /// O ícone da lixeira (Trash) primeiro.
    pub show_trash: bool,
}

impl Default for Desktop {
    fn default() -> Self {
        Self {
            icons: true,
            show_icons: true,
            icon_size: "medium".into(),
            auto_arrange: false,
            align_to_grid: true,
            sort_by: "name".into(),
            show_trash: true,
        }
    }
}

/// Toda a configuração do clover.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub theme: Theme,
    pub float: Float,
    pub tiling: Tiling,
    pub input: Input,
    pub outputs: BTreeMap<String, OutputConfig>,
    pub wallpaper: Wallpaper,
    pub panel: Panel,
    pub start_menu: StartMenu,
    pub files: Files,
    pub notifications: Notifications,
    pub desktop: Desktop,
    pub power: Power,
    /// Comandos rodados ao iniciar a sessão.
    pub autostart: Vec<String>,
    #[serde(skip)]
    pub keys: Keys,
    #[serde(rename = "keys")]
    keys_raw: KeysRaw,
    /// Problemas encontrados ao carregar (mostrados ao usuário; o clover segue com os padrões).
    #[serde(skip)]
    pub errors: Vec<String>,
    /// Arquivo de onde veio (vazio = só os padrões).
    #[serde(skip)]
    pub path: Option<PathBuf>,
}

impl Config {
    /// Caminho do arquivo: `$CLOVER_CONFIG`, senão `$XDG_CONFIG_HOME/clover/config.lua`,
    /// senão `~/.config/clover/config.lua`.
    pub fn default_path() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("CLOVER_CONFIG") {
            return Some(PathBuf::from(p));
        }
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("clover").join("config.lua"))
    }

    /// Carrega do caminho padrão. Sem arquivo: os padrões.
    pub fn load() -> Self {
        match Self::default_path() {
            Some(p) => Self::load_file(&p),
            None => Self::default(),
        }
    }

    /// Carrega o `config.lua` em `path` e o `settings.lua` ao lado dele (das
    /// Configurações; o `config.lua` vence). Arquivos ausentes = padrões; arquivo com
    /// erro = segue sem ele e guarda a mensagem.
    pub fn load_file(path: &Path) -> Self {
        let mut errors = Vec::new();
        let mut read = |p: &Path| match std::fs::read_to_string(p) {
            Ok(src) => Some(src),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => {
                errors.push(format!("{}: {e}", p.display()));
                None
            }
        };
        let settings_path = settings::settings_path(path);
        let settings_src = read(&settings_path);
        let config_src = read(path);
        let mut cfg = Self::load_layers(
            settings_src
                .as_deref()
                .map(|s| (s, settings_path.display().to_string())),
            config_src.as_deref().map(|s| (s, path.display().to_string())),
        );
        cfg.errors.splice(0..0, errors);
        cfg.path = Some(path.to_path_buf());
        cfg
    }

    /// Carrega de um texto Lua (o `name` aparece nas mensagens de erro).
    pub fn load_str(src: &str, name: &str) -> Self {
        Self::load_layers(None, Some((src, name.to_string())))
    }

    /// Padrões → `settings` → `config` (cada um opcional, com o nome para os erros).
    fn load_layers(settings: Option<(&str, String)>, config: Option<(&str, String)>) -> Self {
        let lua = Lua::new();
        let mut errors = Vec::new();
        let mut eval = |layer: Option<(&str, String)>| -> Option<mlua::Table> {
            let (src, name) = layer?;
            match lua.load(src).set_name(format!("@{name}")).eval::<Value>() {
                Ok(Value::Table(t)) => Some(t),
                Ok(Value::Nil) => None,
                Ok(other) => {
                    errors.push(format!(
                        "{name}: the file must return a table (got {})",
                        other.type_name()
                    ));
                    None
                }
                Err(e) => {
                    errors.push(e.to_string());
                    None
                }
            }
        };
        let settings_table = eval(settings);
        let config_table = eval(config);
        let merged = match (settings_table, config_table) {
            (Some(s), Some(c)) => {
                let merge: mlua::Function = lua.load(MERGE_LUA).eval().expect("função de mescla válida");
                merge.call::<mlua::Table>((s, c)).ok()
            }
            (Some(t), None) | (None, Some(t)) => Some(t),
            (None, None) => None,
        };
        let mut cfg = match merged {
            Some(table) => match lua.from_value::<Config>(Value::Table(table)) {
                Ok(cfg) => cfg,
                Err(e) => {
                    errors.push(format!("configuration: {e}"));
                    Self::default()
                }
            },
            None => Self::default(),
        };
        cfg.resolve_keys();
        cfg.errors.splice(0..0, errors);
        cfg
    }

    /// Junta os atalhos do arquivo com os padrões (ver `keymap.rs`).
    fn resolve_keys(&mut self) {
        let raw = std::mem::take(&mut self.keys_raw);
        let inherit = raw.inherit_defaults;
        let (keys, errors) = Keys::resolve(raw, &self.general.mod_key);
        self.keys = keys;
        self.errors.extend(errors);
        self.keys_raw = KeysRaw {
            inherit_defaults: inherit,
            ..KeysRaw::default()
        };
    }

    /// Atalhos de um conjunto já interpretados. Os inválidos ficam de fora e
    /// voltam como mensagens.
    pub fn bindings(&self, set: KeySet) -> (Vec<(Combo, Action)>, Vec<String>) {
        self.keys.bindings(set, &self.general.mod_key)
    }

    /// Cria o `config.lua` inicial (se ainda não existir) e escreve ao lado o
    /// `config-reference.lua` com todas as opções (sempre atualizado). Devolve se
    /// criou o `config.lua`.
    pub fn write_default(path: &Path) -> std::io::Result<bool> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
            std::fs::write(dir.join("config-reference.lua"), REFERENCE_CONFIG_LUA)?;
        }
        if path.exists() {
            return Ok(false);
        }
        std::fs::write(path, USER_CONFIG_TEMPLATE)?;
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_have_no_bad_bindings() {
        let c = Config::default();
        for set in [KeySet::Global, KeySet::Float, KeySet::Tiling, KeySet::Resize] {
            let (b, e) = c.bindings(set);
            assert!(e.is_empty(), "{set:?}: {e:?}");
            assert!(!b.is_empty());
        }
        // i3: Mod+1..0 e Mod+Shift+1..0.
        assert_eq!(c.keys.tiling.get("Mod4+0").unwrap(), "workspace number 10");
        assert_eq!(
            c.keys.tiling.get("Mod4+Shift+3").unwrap(),
            "move container to workspace number 3"
        );
    }

    /// A referência tem exatamente os padrões do código; o modelo do usuário (tudo
    /// comentado) também dá os padrões.
    #[test]
    fn default_file_matches_defaults() {
        let c = Config::load_str(REFERENCE_CONFIG_LUA, "config_reference.lua");
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c, Config::default());
        let t = Config::load_str(USER_CONFIG_TEMPLATE, "user_template.lua");
        assert!(t.errors.is_empty(), "{:?}", t.errors);
        assert_eq!(t, Config::default());
    }

    #[test]
    fn desktop_options() {
        let c = Config::default();
        assert!(c.desktop.icons && c.desktop.show_trash && c.desktop.align_to_grid);
        assert_eq!(
            (c.desktop.icon_size.as_str(), c.desktop.sort_by.as_str()),
            ("medium", "name")
        );
        // O config.lua vence o settings.lua (D15).
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.lua");
        std::fs::write(&config, r#"return { desktop = { icon_size = "small" } }"#).unwrap();
        std::fs::write(
            dir.path().join("settings.lua"),
            r#"return { desktop = { icon_size = "large", auto_arrange = true } }"#,
        )
        .unwrap();
        let c = Config::load_file(&config);
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c.desktop.icon_size, "small");
        assert!(c.desktop.auto_arrange);
    }

    #[test]
    fn tray_and_notification_options() {
        let lua = r#"return {
            panel = { tray_overflow = false, tray_pinned = { "nm-applet" } },
            notifications = { timeout = 8, focus_assist = true },
        }"#;
        let c = Config::load_str(lua, "test.lua");
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert!(!c.panel.tray_overflow);
        assert_eq!(c.panel.tray_pinned, vec!["nm-applet".to_string()]);
        assert_eq!(c.notifications.timeout, 8);
        assert!(c.notifications.focus_assist);
        // O padrão tem a Central de Ações depois do relógio.
        let right = Config::default().panel.right;
        let clock = right.iter().position(|i| i == "clock").unwrap();
        assert_eq!(right[clock + 1], "notifications");
    }

    /// Configurações (settings.lua) mudam o que o config.lua não define; o config.lua vence.
    #[test]
    fn settings_layer() {
        let dir = tempfile::tempdir().unwrap();
        let config = dir.path().join("config.lua");
        std::fs::write(&config, r#"return { input = { mouse = { speed = 0.5 } } }"#).unwrap();
        std::fs::write(
            dir.path().join("settings.lua"),
            r#"return { input = { mouse = { speed = -0.5, natural_scroll = true } }, autostart = { "a" } }"#,
        )
        .unwrap();
        let c = Config::load_file(&config);
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c.input.mouse.speed, 0.5);
        assert!(c.input.mouse.natural_scroll);
        assert_eq!(c.autostart, vec!["a"]);
        assert_eq!(c.input.touchpad, Touchpad::default());
        // Settings quebrado: segue com o config.lua e avisa.
        std::fs::write(dir.path().join("settings.lua"), "return {").unwrap();
        let c = Config::load_file(&config);
        assert_eq!(c.errors.len(), 1);
        assert_eq!(c.input.mouse.speed, 0.5);
    }

    #[test]
    fn partial_table_keeps_defaults() {
        let c = Config::load_str(
            r##"return {
                general = { mode = "tiling" },
                theme = { colors = { titlebar_active = "#101010" }, title_height = 32 },
                keys = { tiling = { ["Mod+Return"] = "exec alacritty", ["Mod+h"] = false } },
            }"##,
            "t",
        );
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c.general.mode, WmMode::Tiling);
        assert_eq!(c.general.mod_key, "Mod4");
        assert_eq!(c.theme.title_height, 32);
        assert_eq!(c.theme.button_width, 46);
        assert_eq!(c.theme.colors.titlebar_active, Color::hex(0x101010));
        assert_eq!(c.theme.colors.close_hover, Color::hex(0xE81123));
        assert_eq!(c.keys.tiling.get("Mod4+Return").unwrap(), "exec alacritty");
        assert!(!c.keys.tiling.contains_key("Mod4+h"));
        assert!(c.keys.tiling.contains_key("Mod4+v"));
    }

    #[test]
    fn without_inherited_keys() {
        let c = Config::load_str(
            r#"return { keys = { inherit_defaults = false, float = { ["Alt+F4"] = "kill" } } }"#,
            "t",
        );
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c.keys.float.len(), 1);
        assert!(c.keys.tiling.is_empty());
    }

    #[test]
    fn lua_code_works() {
        let c = Config::load_str(
            r#"
            local gap = 4
            local t = { tiling = { gaps_inner = gap * 2 }, autostart = {} }
            for i = 1, 3 do t.autostart[i] = "app" .. i end
            return t
            "#,
            "t",
        );
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c.tiling.gaps_inner, 8);
        assert_eq!(c.autostart, vec!["app1", "app2", "app3"]);
    }

    #[test]
    fn terminals() {
        assert_eq!(resolve_terminal("konsole"), "konsole");
        assert_eq!(terminal_command("foot", "ls"), vec!["foot", "sh", "-c", "ls"]);
        assert_eq!(
            terminal_command("konsole", "ls"),
            vec!["konsole", "-e", "sh", "-c", "ls"]
        );
        assert_eq!(
            terminal_command("gnome-terminal", "ls"),
            vec!["gnome-terminal", "--", "sh", "-c", "ls"]
        );
    }

    #[test]
    fn errors_fall_back_to_defaults() {
        let c = Config::load_str("return { general = { mode = 'diagonal' } }", "t");
        assert_eq!(c.errors.len(), 1);
        assert_eq!(c.general, General::default());

        let c = Config::load_str("return {", "t");
        assert_eq!(c.errors.len(), 1);

        let c = Config::load_str("return 42", "t");
        assert!(c.errors[0].contains("must return a table"), "{:?}", c.errors);

        let c = Config::load_str(r##"return { theme = { colors = { accent = "#xyz123" } } }"##, "t");
        assert_eq!(c.errors.len(), 1);
    }

    #[test]
    fn bad_bindings_reported() {
        let c = Config::load_str(
            r#"return { keys = { float = { ["Hyper+x"] = "kill", ["Mod+x"] = "fly" } } }"#,
            "t",
        );
        let (_, errors) = c.bindings(KeySet::Float);
        assert_eq!(errors.len(), 2, "{errors:?}");
    }

    #[test]
    fn wallpaper_and_outputs() {
        let c = Config::load_str(
            r#"return {
                wallpaper = { mode = "per_output", outputs = {
                    ["HDMI-A-1"] = { path = "/a.png", fit = "center" },
                    ["eDP-1"] = { path = "/b.png" },
                } },
                outputs = { ["eDP-1"] = { mode = "1920x1080@60", scale = 1.25, position = { 0, 0 } } },
            }"#,
            "t",
        );
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c.wallpaper.mode, WallpaperMode::PerOutput);
        assert_eq!(c.wallpaper.outputs["HDMI-A-1"].fit, Some(Fit::Center));
        assert_eq!(c.wallpaper.outputs["eDP-1"].fit, None);
        assert_eq!(c.outputs["eDP-1"].scale, 1.25);
        assert_eq!(c.outputs["eDP-1"].position, Some([0, 0]));
    }

    #[test]
    fn power_defaults_and_overrides() {
        let c = Config::default();
        assert_eq!(
            c.power.times(false),
            IdleTimes {
                screen_off: 10,
                sleep: 30
            }
        );
        assert_eq!(
            c.power.times(true),
            IdleTimes {
                screen_off: 5,
                sleep: 15
            }
        );
        assert!(c.general.primary_selection);
        assert!(c.general.screen_capture);
        assert_eq!(c.theme.colors.attention, Color::hex(0xCA5010));

        // Só um número: o outro continua com o padrão daquela fonte de energia.
        let c = Config::load_str(
            "return { power = { on_battery = { screen_off = 3 }, plugged_in = { sleep = -5 } } }",
            "t",
        );
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(
            c.power.times(true),
            IdleTimes {
                screen_off: 3,
                sleep: 15
            }
        );
        // Negativo vale 0 ("Never").
        assert_eq!(
            c.power.times(false),
            IdleTimes {
                screen_off: 10,
                sleep: 0
            }
        );
    }

    #[test]
    fn media_keys_in_both_modes() {
        // `global` vale nos dois modos (float e tiling).
        let c = Config::default();
        let (global, errors) = c.keys.bindings(KeySet::Global, "Mod4");
        assert!(errors.is_empty(), "{errors:?}");
        let action_of = |list: &[(Combo, Action)], name: &str| {
            let combo = Combo::parse(name, "Mod4").unwrap();
            list.iter().find(|(c, _)| *c == combo).map(|(_, a)| a.clone())
        };
        assert_eq!(
            action_of(&global, "XF86AudioRaiseVolume"),
            Some(Action::Volume(VolumeArg::Up))
        );
        assert_eq!(
            action_of(&global, "XF86MonBrightnessDown"),
            Some(Action::Brightness(StepArg::Down))
        );
        assert_eq!(global.iter().filter(|(_, a)| a.works_when_locked()).count(), 11);
        assert_eq!(
            action_of(&global, "Mod+Shift+s"),
            Some(Action::Screenshot(ScreenshotArg::Snip))
        );
        assert_eq!(
            action_of(&global, "Print"),
            Some(Action::Screenshot(ScreenshotArg::Screen))
        );

        // O usuário troca o atalho.
        let c = Config::load_str(
            r#"return { keys = { global = { ["XF86AudioRaiseVolume"] = "exec mytool" } } }"#,
            "t",
        );
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        let (global, _) = c.keys.bindings(KeySet::Global, "Mod4");
        assert_eq!(
            action_of(&global, "XF86AudioRaiseVolume"),
            Some(Action::Exec("mytool".into()))
        );
    }

    #[test]
    fn files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("clover").join("config.lua");
        // Sem arquivo: padrões, sem erro.
        let c = Config::load_file(&path);
        assert!(c.errors.is_empty());
        assert_eq!(c.path.as_deref(), Some(path.as_path()));
        // Escreve o modelo uma vez só; a referência fica ao lado.
        assert!(Config::write_default(&path).unwrap());
        assert!(!Config::write_default(&path).unwrap());
        assert!(path.with_file_name("config-reference.lua").exists());
        let c = Config::load_file(&path);
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c.theme, Theme::default());
    }
}
