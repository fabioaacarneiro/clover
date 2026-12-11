//! Atalhos do `config.lua`: as tabelas padrão (Windows 10 no float, i3 no tiling)
//! e a mescla com o que o usuário escreveu.

use std::collections::BTreeMap;

use serde::Deserialize;

use crate::keys::{Action, Combo};

/// Valor de um atalho no Lua: a ação (`"exec foot"`) ou `false` para desligar o padrão.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub(crate) enum BindingValue {
    Action(String),
    Off(bool),
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(default)]
pub(crate) struct KeysRaw {
    pub(crate) inherit_defaults: bool,
    pub(crate) global: BTreeMap<String, BindingValue>,
    pub(crate) float: BTreeMap<String, BindingValue>,
    pub(crate) tiling: BTreeMap<String, BindingValue>,
    pub(crate) resize: BTreeMap<String, BindingValue>,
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
        Keys::defaults("Mod4")
    }
}

impl Keys {
    fn empty() -> Self {
        Keys {
            global: BTreeMap::new(),
            float: BTreeMap::new(),
            tiling: BTreeMap::new(),
            resize: BTreeMap::new(),
        }
    }

    /// Os atalhos padrão, com `Mod` já trocado pela tecla principal (`general.mod`).
    pub fn defaults(main_mod: &str) -> Self {
        let mut tiling: Vec<(String, String)> = to_owned(DEFAULT_TILING_KEYS);
        // i3: Mod+1..Mod+0 vão para os workspaces 1..10; com Shift, levam a janela.
        for n in 1..=10 {
            let key = n % 10;
            tiling.push((format!("Mod+{key}"), format!("workspace number {n}")));
            tiling.push((
                format!("Mod+Shift+{key}"),
                format!("move container to workspace number {n}"),
            ));
        }
        Keys {
            global: normalized(to_owned(DEFAULT_GLOBAL_KEYS), main_mod),
            float: normalized(to_owned(DEFAULT_FLOAT_KEYS), main_mod),
            tiling: normalized(tiling, main_mod),
            resize: normalized(to_owned(DEFAULT_RESIZE_KEYS), main_mod),
        }
    }

    /// Junta os atalhos do arquivo com os padrões. As combinações são comparadas já
    /// normalizadas: `Super+Return`, `Mod4+Return` e `Mod+Return` são a mesma.
    /// `false` desliga um atalho. Devolve também os avisos (combinação repetida).
    pub(crate) fn resolve(raw: KeysRaw, main_mod: &str) -> (Keys, Vec<String>) {
        let mut keys = if raw.inherit_defaults {
            Keys::defaults(main_mod)
        } else {
            Keys::empty()
        };
        let mut errors = Vec::new();
        merge(&mut keys.global, raw.global, main_mod, "global", &mut errors);
        merge(&mut keys.float, raw.float, main_mod, "float", &mut errors);
        merge(&mut keys.tiling, raw.tiling, main_mod, "tiling", &mut errors);
        merge(&mut keys.resize, raw.resize, main_mod, "resize", &mut errors);
        (keys, errors)
    }

    /// Atalhos de um conjunto já interpretados; os inválidos voltam como mensagens.
    pub fn bindings(&self, set: KeySet, main_mod: &str) -> (Vec<(Combo, Action)>, Vec<String>) {
        let map = match set {
            KeySet::Global => &self.global,
            KeySet::Float => &self.float,
            KeySet::Tiling => &self.tiling,
            KeySet::Resize => &self.resize,
        };
        let mut out = Vec::new();
        let mut errors = Vec::new();
        for (combo, action) in map {
            let combo = Combo::parse(combo, main_mod);
            let action = Action::parse(action);
            match (combo, action) {
                (Ok(c), Ok(a)) => out.push((c, a)),
                (Err(e), _) => errors.push(format!("keys: {e}")),
                (_, Err(e)) => errors.push(format!("keys: {e}")),
            }
        }
        (out, errors)
    }
}

fn to_owned(list: &[(&str, &str)]) -> Vec<(String, String)> {
    list.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

/// Escreve a combinação sempre do mesmo jeito (`Mod4+Shift+q`). Se não der para
/// ler, fica como está (o erro aparece depois, em `bindings`).
fn normalize(combo: &str, main_mod: &str) -> String {
    match Combo::parse(combo, main_mod) {
        Ok(c) => c.to_string(),
        Err(_) => combo.to_string(),
    }
}

fn normalized(list: Vec<(String, String)>, main_mod: &str) -> BTreeMap<String, String> {
    list.into_iter()
        .map(|(k, v)| (normalize(&k, main_mod), v))
        .collect()
}

fn merge(
    dst: &mut BTreeMap<String, String>,
    src: BTreeMap<String, BindingValue>,
    main_mod: &str,
    set_name: &str,
    errors: &mut Vec<String>,
) {
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    for (written, value) in src {
        let combo = normalize(&written, main_mod);
        if let Some(first) = seen.insert(combo.clone(), written.clone()) {
            errors.push(format!(
                "keys.{set_name}: '{first}' and '{written}' are the same key combination"
            ));
        }
        match value {
            BindingValue::Action(action) => {
                dst.insert(combo, action);
            }
            BindingValue::Off(_) => {
                dst.remove(&combo);
            }
        }
    }
}

/// Atalhos dos dois modos.
const DEFAULT_GLOBAL_KEYS: &[(&str, &str)] = &[
    ("Mod4", "start_menu"),
    ("Mod+Shift+t", "layout_mode toggle"),
    ("Mod+Shift+c", "reload"),
    ("Mod+Shift+e", "exit"),
    // Teclas de som, mídia e brilho (sem modificador; valem também com a tela bloqueada).
    ("XF86AudioRaiseVolume", "volume up"),
    ("XF86AudioLowerVolume", "volume down"),
    ("XF86AudioMute", "volume mute"),
    ("XF86AudioMicMute", "mic mute"),
    ("XF86AudioPlay", "media play_pause"),
    ("XF86AudioPause", "media pause"),
    ("XF86AudioNext", "media next"),
    ("XF86AudioPrev", "media prev"),
    ("XF86AudioStop", "media stop"),
    ("XF86MonBrightnessUp", "brightness up"),
    ("XF86MonBrightnessDown", "brightness down"),
    // Prints de tela, como no Windows 10.
    ("Print", "screenshot screen"),
    ("Mod+Print", "screenshot save"),
    ("Alt+Print", "screenshot window"),
    ("Mod+Shift+s", "screenshot snip"),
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

impl KeySet {
    pub const ALL: [KeySet; 4] = [KeySet::Global, KeySet::Float, KeySet::Tiling, KeySet::Resize];

    /// O nome da tabela no `config.lua` (`keys.tiling`).
    pub fn name(self) -> &'static str {
        match self {
            KeySet::Global => "global",
            KeySet::Float => "float",
            KeySet::Tiling => "tiling",
            KeySet::Resize => "resize",
        }
    }

    /// Os atalhos deste conjunto.
    pub fn of(self, keys: &Keys) -> &BTreeMap<String, String> {
        match self {
            KeySet::Global => &keys.global,
            KeySet::Float => &keys.float,
            KeySet::Tiling => &keys.tiling,
            KeySet::Resize => &keys.resize,
        }
    }
}

/// Confere um atalho escrito à mão (nas Configurações). Devolve a combinação escrita
/// do jeito do clover (`Super+Shift+Q` → `Mod4+Shift+q`), ou o problema.
pub fn check_binding(combo: &str, action: &str, main_mod: &str) -> Result<String, String> {
    let combo = Combo::parse(combo.trim(), main_mod)?.to_string();
    Action::parse(action.trim())?;
    // O `.` separa os caminhos do settings.lua.
    if combo.contains('.') {
        return Err("write the key name (period), not '.'".into());
    }
    Ok(combo)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conferir_atalho_escrito() {
        assert_eq!(
            check_binding(" Super+Shift+Return ", "exec foot", "Mod4"),
            Ok("Mod4+Shift+Return".into())
        );
        assert_eq!(check_binding("Mod+t", "kill", "Mod4"), Ok("Mod4+t".into()));
        assert!(check_binding("Hyper+x", "kill", "Mod4").is_err());
        assert!(check_binding("Mod+x", "fly away", "Mod4").is_err());
        assert_eq!(KeySet::Tiling.name(), "tiling");
    }

    fn raw(tiling: &[(&str, BindingValue)]) -> KeysRaw {
        KeysRaw {
            tiling: tiling.iter().map(|(k, v)| (k.to_string(), v.clone())).collect(),
            ..KeysRaw::default()
        }
    }

    #[test]
    fn different_spellings_replace_the_default() {
        let action = BindingValue::Action("exec alacritty".into());
        for spelling in [
            "Super+Return",
            "Mod4+Return",
            "mod+Return",
            "$mod+Return",
            "win+Return",
        ] {
            let (keys, errors) = Keys::resolve(raw(&[(spelling, action.clone())]), "Mod4");
            assert!(errors.is_empty(), "{errors:?}");
            assert_eq!(
                keys.tiling.get("Mod4+Return").map(String::as_str),
                Some("exec alacritty"),
                "{spelling}"
            );
            assert_eq!(keys.tiling.len(), Keys::defaults("Mod4").tiling.len());
        }
        let (keys, _) = Keys::resolve(raw(&[("Super+h", BindingValue::Off(false))]), "Mod4");
        assert!(!keys.tiling.contains_key("Mod4+h"));
    }

    #[test]
    fn duplicates_reported() {
        let a = BindingValue::Action("kill".into());
        let (_, errors) = Keys::resolve(raw(&[("Super+x", a.clone()), ("Mod4+x", a)]), "Mod4");
        assert_eq!(errors.len(), 1, "{errors:?}");
    }

    #[test]
    fn main_mod_applies_to_defaults() {
        let keys = Keys::defaults("Mod1");
        assert!(keys.tiling.contains_key("Mod1+Return"));
        assert!(!keys.tiling.contains_key("Mod4+Return"));
    }
}
