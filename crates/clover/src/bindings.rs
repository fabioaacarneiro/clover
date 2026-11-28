//! Atalhos prontos para comparar com as teclas apertadas.
//!
//! O `clover-config` entrega os atalhos como texto (`Mod4+Shift+q` → `kill`). Aqui
//! cada tecla vira um *keysym* do xkb (o código da tecla já pelo layout do teclado),
//! uma vez só, ao carregar a configuração.

use clover_config::{Action, Combo, Config, KeyMode, KeySet, Mods, WmMode};
use smithay::input::keyboard::{Keysym, ModifiersState, xkb};

/// Um atalho.
#[derive(Clone, Debug)]
pub struct Binding {
    pub mods: Mods,
    /// `None` = só o modificador, tocado e solto (ex.: a tecla Windows sozinha).
    pub key: Option<Keysym>,
    pub action: Action,
}

/// Todos os atalhos, por conjunto.
#[derive(Clone, Debug, Default)]
pub struct Bindings {
    /// Valem nos dois modos.
    pub global: Vec<Binding>,
    /// Só no modo float (Windows 10).
    pub float: Vec<Binding>,
    /// Só no modo tiling (i3).
    pub tiling: Vec<Binding>,
    /// Dentro do `mode resize` do i3.
    pub resize: Vec<Binding>,
    /// A tecla principal (`general.mod`), para o `Mod`+arrastar.
    pub main_mod: Mods,
}

/// Nome de tecla do xkb → keysym (aceita maiúsculas/minúsculas trocadas).
fn keysym_by_name(name: &str) -> Option<Keysym> {
    let exact = xkb::keysym_from_name(name, xkb::KEYSYM_NO_FLAGS);
    if exact.raw() != 0 {
        return Some(exact);
    }
    let any_case = xkb::keysym_from_name(name, xkb::KEYSYM_CASE_INSENSITIVE);
    if any_case.raw() != 0 { Some(any_case) } else { None }
}

/// Os modificadores apertados agora, no formato do `clover-config`.
pub fn mods_of(m: &ModifiersState) -> Mods {
    Mods {
        logo: m.logo,
        alt: m.alt,
        ctrl: m.ctrl,
        shift: m.shift,
    }
}

/// `pressed` inclui todos os modificadores de `needed`?
pub fn has_mods(pressed: Mods, needed: Mods) -> bool {
    (pressed.logo || !needed.logo)
        && (pressed.alt || !needed.alt)
        && (pressed.ctrl || !needed.ctrl)
        && (pressed.shift || !needed.shift)
}

impl Bindings {
    /// Monta os atalhos. Devolve também as mensagens dos que não deu para ler.
    pub fn from_config(cfg: &Config) -> (Self, Vec<String>) {
        let mut errors = Vec::new();
        let main_mod = match Combo::parse(&cfg.general.mod_key, &cfg.general.mod_key) {
            Ok(combo) => combo.mods,
            Err(e) => {
                errors.push(format!("general.mod: {e}"));
                Mods {
                    logo: true,
                    ..Mods::default()
                }
            }
        };
        let bindings = Self {
            global: build_set(cfg, KeySet::Global, &mut errors),
            float: build_set(cfg, KeySet::Float, &mut errors),
            tiling: build_set(cfg, KeySet::Tiling, &mut errors),
            resize: build_set(cfg, KeySet::Resize, &mut errors),
            main_mod,
        };
        (bindings, errors)
    }

    /// O atalho para a tecla `syms` com os modificadores `mods`, ou `None`.
    /// O conjunto do modo atual vem antes do global.
    pub fn find(&self, mode: WmMode, key_mode: KeyMode, mods: Mods, syms: &[Keysym]) -> Option<Action> {
        let sets: [&Vec<Binding>; 2] = match (key_mode, mode) {
            (KeyMode::Resize, _) => [&self.resize, &self.resize],
            (KeyMode::Default, WmMode::Float) => [&self.float, &self.global],
            (KeyMode::Default, WmMode::Tiling) => [&self.tiling, &self.global],
        };
        for set in sets {
            for binding in set {
                if binding.mods != mods {
                    continue;
                }
                let key_matches = match binding.key {
                    Some(key) => syms.contains(&key),
                    None => syms.is_empty(),
                };
                if key_matches {
                    return Some(binding.action.clone());
                }
            }
        }
        None
    }
}

fn build_set(cfg: &Config, set: KeySet, errors: &mut Vec<String>) -> Vec<Binding> {
    let (list, parse_errors) = cfg.bindings(set);
    errors.extend(parse_errors);
    let mut out = Vec::new();
    for (combo, action) in list {
        let key = match &combo.key {
            None => None,
            Some(name) => match keysym_by_name(name) {
                Some(k) => Some(k),
                None => {
                    errors.push(format!("keys: unknown key '{name}' in '{combo}'"));
                    continue;
                }
            },
        };
        out.push(Binding {
            mods: combo.mods,
            key,
            action,
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use clover_config::{Dir, ModeArg};

    #[test]
    fn find_bindings() {
        let (b, errors) = Bindings::from_config(&Config::default());
        assert!(errors.is_empty(), "{errors:?}");
        let logo = Mods {
            logo: true,
            ..Mods::default()
        };
        let logo_shift = Mods { shift: true, ..logo };
        let alt = Mods {
            alt: true,
            ..Mods::default()
        };
        let q = xkb::keysym_from_name("q", 0);
        let t = xkb::keysym_from_name("t", 0);
        let normal = KeyMode::Default;
        // i3 no tiling.
        assert_eq!(
            b.find(WmMode::Tiling, normal, logo_shift, &[q]),
            Some(Action::Kill)
        );
        assert!(matches!(
            b.find(WmMode::Tiling, normal, logo, &[Keysym::Return]),
            Some(Action::Exec(_))
        ));
        assert_eq!(
            b.find(WmMode::Tiling, normal, logo, &[Keysym::Up]),
            Some(Action::Focus(Dir::Up))
        );
        // Windows 10 no float.
        assert_eq!(
            b.find(WmMode::Float, normal, alt, &[Keysym::F4]),
            Some(Action::Kill)
        );
        assert_eq!(
            b.find(WmMode::Float, normal, logo, &[Keysym::Up]),
            Some(Action::MaximizeToggle)
        );
        assert_eq!(b.find(WmMode::Float, normal, logo_shift, &[q]), None);
        // Globais nos dois modos.
        for mode in [WmMode::Float, WmMode::Tiling] {
            assert_eq!(
                b.find(mode, normal, logo_shift, &[t]),
                Some(Action::LayoutMode(ModeArg::Toggle))
            );
            assert_eq!(b.find(mode, normal, logo, &[]), Some(Action::StartMenu));
        }
        // Modo resize do i3.
        let escape = b.find(
            WmMode::Tiling,
            KeyMode::Resize,
            Mods::default(),
            &[Keysym::Escape],
        );
        assert_eq!(escape, Some(Action::Mode(KeyMode::Default)));
        assert_eq!(b.main_mod, logo);
    }

    #[test]
    fn unknown_key_reported() {
        let cfg = Config::load_str(
            r#"return { keys = { float = { ["Mod+NoSuchKey"] = "kill" } } }"#,
            "t",
        );
        let (_, errors) = Bindings::from_config(&cfg);
        assert_eq!(errors.len(), 1, "{errors:?}");
    }

    #[test]
    fn modifier_check() {
        let logo = Mods {
            logo: true,
            ..Mods::default()
        };
        let logo_shift = Mods { shift: true, ..logo };
        assert!(has_mods(logo_shift, logo));
        assert!(!has_mods(Mods::default(), logo));
    }
}
