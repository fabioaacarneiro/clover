//! Configuração do olwm: `~/.config/olwm/config.lua` (regra 14 do CONTEXT).
//!
//! O arquivo é um script Lua que **retorna uma tabela**. Tudo o que faltar na tabela
//! vem dos padrões ([`Config::default`]). Um erro no arquivo nunca derruba o olwm:
//! ele usa os padrões e guarda a mensagem em [`Config::errors`].

mod color;
mod keys;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use mlua::{Lua, LuaSerdeExt, Value};
use serde::Deserialize;

pub use color::Color;
pub use keys::{Action, Combo, Dir, Layout, ModeArg, Mods, Resize, Split};

/// O arquivo padrão, comentado, escrito em `~/.config/olwm/config.lua`.
pub const DEFAULT_CONFIG_LUA: &str = include_str!("default_config.lua");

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
}

impl Default for General {
    fn default() -> Self {
        Self {
            mode: WmMode::Float,
            mod_key: "Mod4".into(),
            terminal: "auto".into(),
            file_manager: "olwm-files".into(),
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
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub struct Theme {
    /// Família da fonte (a sans do sistema por padrão: nada de fontes da Microsoft).
    pub font: String,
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
    /// Barra de título nas janelas lado a lado (o i3 usa `normal`; `none` esconde).
    pub titlebars: bool,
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
                "show_desktop",
            ]),
            clock_format: "%H:%M".into(),
            date_format: "%d/%m/%Y".into(),
        }
    }
}

/// Valor de um atalho no Lua: a ação (`"exec foot"`) ou `false` para desligar o padrão.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
enum BindingValue {
    Action(String),
    Off(bool),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
struct KeysRaw {
    inherit_defaults: bool,
    global: BTreeMap<String, BindingValue>,
    float: BTreeMap<String, BindingValue>,
    tiling: BTreeMap<String, BindingValue>,
    resize: BTreeMap<String, BindingValue>,
}

impl Default for KeysRaw {
    fn default() -> Self {
        Self {
            inherit_defaults: true,
            global: BTreeMap::new(),
            float: BTreeMap::new(),
            tiling: BTreeMap::new(),
            resize: BTreeMap::new(),
        }
    }
}

/// Atalhos já resolvidos (texto, como no arquivo). Conjuntos:
/// - `global`: valem nos dois modos;
/// - `float`: só no modo float (atalhos do Windows 10);
/// - `tiling`: só no modo tiling (atalhos do i3);
/// - `resize`: o modo de redimensionar do i3 (`mode resize`).
#[derive(Clone, Debug, PartialEq)]
pub struct Keys {
    pub global: BTreeMap<String, String>,
    pub float: BTreeMap<String, String>,
    pub tiling: BTreeMap<String, String>,
    pub resize: BTreeMap<String, String>,
}

impl Default for Keys {
    fn default() -> Self {
        let m = |list: &[(&str, &str)]| list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        let mut tiling: BTreeMap<String, String> = m(DEFAULT_TILING_KEYS);
        for n in 1..=10 {
            let key = (n % 10).to_string();
            tiling.insert(format!("Mod+{key}"), format!("workspace number {n}"));
            tiling.insert(
                format!("Mod+Shift+{key}"),
                format!("move container to workspace number {n}"),
            );
        }
        Self {
            global: m(DEFAULT_GLOBAL_KEYS),
            float: m(DEFAULT_FLOAT_KEYS),
            tiling,
            resize: m(DEFAULT_RESIZE_KEYS),
        }
    }
}

/// Atalhos dos dois modos.
const DEFAULT_GLOBAL_KEYS: &[(&str, &str)] = &[
    ("Mod4", "start_menu"),
    ("Mod+Shift+t", "layout_mode toggle"),
    ("Mod+Shift+c", "reload"),
];

/// Modo float: os atalhos do Windows 10.
const DEFAULT_FLOAT_KEYS: &[(&str, &str)] = &[
    ("Alt+F4", "kill"),
    ("Alt+Tab", "switch_window next"),
    ("Alt+Shift+Tab", "switch_window prev"),
    ("Mod+Up", "maximize toggle"),
    ("Mod+Down", "minimize_or_restore"),
    ("Mod+Left", "snap left"),
    ("Mod+Right", "snap right"),
    ("Mod+d", "show_desktop"),
    ("Mod+e", "exec $file_manager"),
    ("Mod+l", "lock"),
    ("Mod+Return", "exec $terminal"),
];

/// Modo tiling: os atalhos padrão do i3 (`Mod+1..0` são somados em [`Keys::default`]).
const DEFAULT_TILING_KEYS: &[(&str, &str)] = &[
    ("Mod+Return", "exec $terminal"),
    ("Mod+Shift+q", "kill"),
    ("Mod+d", "start_menu"),
    ("Mod+j", "focus left"),
    ("Mod+k", "focus down"),
    ("Mod+l", "focus up"),
    ("Mod+semicolon", "focus right"),
    ("Mod+Left", "focus left"),
    ("Mod+Down", "focus down"),
    ("Mod+Up", "focus up"),
    ("Mod+Right", "focus right"),
    ("Mod+Shift+j", "move left"),
    ("Mod+Shift+k", "move down"),
    ("Mod+Shift+l", "move up"),
    ("Mod+Shift+semicolon", "move right"),
    ("Mod+Shift+Left", "move left"),
    ("Mod+Shift+Down", "move down"),
    ("Mod+Shift+Up", "move up"),
    ("Mod+Shift+Right", "move right"),
    ("Mod+h", "split h"),
    ("Mod+v", "split v"),
    ("Mod+f", "fullscreen toggle"),
    ("Mod+s", "layout stacking"),
    ("Mod+w", "layout tabbed"),
    ("Mod+e", "layout toggle split"),
    ("Mod+Shift+space", "floating toggle"),
    ("Mod+space", "focus mode_toggle"),
    ("Mod+a", "focus parent"),
    ("Mod+Shift+r", "restart"),
    ("Mod+Shift+e", "exit"),
    ("Mod+r", "mode resize"),
];

/// Dentro do `mode resize` do i3.
const DEFAULT_RESIZE_KEYS: &[(&str, &str)] = &[
    ("j", "resize shrink width 10"),
    ("k", "resize grow height 10"),
    ("l", "resize shrink height 10"),
    ("semicolon", "resize grow width 10"),
    ("Left", "resize shrink width 10"),
    ("Down", "resize grow height 10"),
    ("Up", "resize shrink height 10"),
    ("Right", "resize grow width 10"),
    ("Return", "mode default"),
    ("Escape", "mode default"),
    ("Mod+r", "mode default"),
];

/// Conjunto de atalhos.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeySet {
    Global,
    Float,
    Tiling,
    Resize,
}

/// Toda a configuração do olwm.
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
    /// Comandos rodados ao iniciar a sessão.
    pub autostart: Vec<String>,
    #[serde(skip)]
    pub keys: Keys,
    #[serde(rename = "keys")]
    keys_raw: KeysRaw,
    /// Problemas encontrados ao carregar (mostrados ao usuário; o olwm segue com os padrões).
    #[serde(skip)]
    pub errors: Vec<String>,
    /// Arquivo de onde veio (vazio = só os padrões).
    #[serde(skip)]
    pub path: Option<PathBuf>,
}

impl Config {
    /// Caminho do arquivo: `$OLWM_CONFIG`, senão `$XDG_CONFIG_HOME/olwm/config.lua`,
    /// senão `~/.config/olwm/config.lua`.
    pub fn default_path() -> Option<PathBuf> {
        if let Some(p) = std::env::var_os("OLWM_CONFIG") {
            return Some(PathBuf::from(p));
        }
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))?;
        Some(base.join("olwm").join("config.lua"))
    }

    /// Carrega do caminho padrão. Sem arquivo: os padrões.
    pub fn load() -> Self {
        match Self::default_path() {
            Some(p) => Self::load_file(&p),
            None => Self::default(),
        }
    }

    /// Carrega um arquivo. Arquivo ausente = padrões; arquivo com erro = padrões + erro.
    pub fn load_file(path: &Path) -> Self {
        let mut cfg = match std::fs::read_to_string(path) {
            Ok(src) => Self::load_str(&src, &path.display().to_string()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => {
                let mut c = Self::default();
                c.errors.push(format!("{}: {e}", path.display()));
                c
            }
        };
        cfg.path = Some(path.to_path_buf());
        cfg
    }

    /// Carrega de um texto Lua (o `name` aparece nas mensagens de erro).
    pub fn load_str(src: &str, name: &str) -> Self {
        match Self::eval(src, name) {
            Ok(mut cfg) => {
                cfg.resolve_keys();
                cfg
            }
            Err(e) => {
                let mut c = Self::default();
                c.errors.push(e);
                c
            }
        }
    }

    fn eval(src: &str, name: &str) -> Result<Self, String> {
        let lua = Lua::new();
        let value: Value = lua
            .load(src)
            .set_name(format!("@{name}"))
            .eval()
            .map_err(|e| e.to_string())?;
        match value {
            Value::Nil => Ok(Self::default()),
            Value::Table(_) => lua.from_value(value).map_err(|e| format!("{name}: {e}")),
            other => Err(format!(
                "{name}: the file must return a table (got {})",
                other.type_name()
            )),
        }
    }

    /// Junta os atalhos do arquivo com os padrões (`false` desliga um padrão).
    fn resolve_keys(&mut self) {
        let raw = std::mem::take(&mut self.keys_raw);
        let mut keys = if raw.inherit_defaults {
            Keys::default()
        } else {
            Keys {
                global: BTreeMap::new(),
                float: BTreeMap::new(),
                tiling: BTreeMap::new(),
                resize: BTreeMap::new(),
            }
        };
        let merge = |dst: &mut BTreeMap<String, String>, src: BTreeMap<String, BindingValue>| {
            for (k, v) in src {
                match v {
                    BindingValue::Action(a) => {
                        dst.insert(k, a);
                    }
                    BindingValue::Off(_) => {
                        dst.remove(&k);
                    }
                }
            }
        };
        merge(&mut keys.global, raw.global);
        merge(&mut keys.float, raw.float);
        merge(&mut keys.tiling, raw.tiling);
        merge(&mut keys.resize, raw.resize);
        self.keys = keys;
        self.keys_raw = KeysRaw {
            inherit_defaults: raw.inherit_defaults,
            ..KeysRaw::default()
        };
    }

    /// Atalhos de um conjunto já interpretados. Os inválidos ficam de fora e
    /// voltam como mensagens em `errors`.
    pub fn bindings(&self, set: KeySet) -> (Vec<(Combo, Action)>, Vec<String>) {
        let map = match set {
            KeySet::Global => &self.keys.global,
            KeySet::Float => &self.keys.float,
            KeySet::Tiling => &self.keys.tiling,
            KeySet::Resize => &self.keys.resize,
        };
        let mut out = Vec::new();
        let mut errors = Vec::new();
        for (combo, action) in map {
            match (Combo::parse(combo, &self.general.mod_key), Action::parse(action)) {
                (Ok(c), Ok(a)) => out.push((c, a)),
                (Err(e), _) | (_, Err(e)) => errors.push(format!("keys: {e}")),
            }
        }
        (out, errors)
    }

    /// Escreve o arquivo padrão comentado, se ainda não existir. Devolve se escreveu.
    pub fn write_default(path: &Path) -> std::io::Result<bool> {
        if path.exists() {
            return Ok(false);
        }
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(path, DEFAULT_CONFIG_LUA)?;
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
        assert_eq!(c.keys.tiling.get("Mod+0").unwrap(), "workspace number 10");
        assert_eq!(
            c.keys.tiling.get("Mod+Shift+3").unwrap(),
            "move container to workspace number 3"
        );
    }

    /// O arquivo padrão escrito para o usuário tem exatamente os padrões do código.
    #[test]
    fn default_file_matches_defaults() {
        let c = Config::load_str(DEFAULT_CONFIG_LUA, "default_config.lua");
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c, Config::default());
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
        assert_eq!(c.keys.tiling.get("Mod+Return").unwrap(), "exec alacritty");
        assert!(!c.keys.tiling.contains_key("Mod+h"));
        assert!(c.keys.tiling.contains_key("Mod+v"));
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
    fn files() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("olwm").join("config.lua");
        // Sem arquivo: padrões, sem erro.
        let c = Config::load_file(&path);
        assert!(c.errors.is_empty());
        assert_eq!(c.path.as_deref(), Some(path.as_path()));
        // Escreve o padrão uma vez só.
        assert!(Config::write_default(&path).unwrap());
        assert!(!Config::write_default(&path).unwrap());
        let c = Config::load_file(&path);
        assert!(c.errors.is_empty(), "{:?}", c.errors);
        assert_eq!(c.theme, Theme::default());
    }
}
