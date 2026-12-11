//! Atalhos de teclado: combinações (`Mod4+Shift+q`) e ações no estilo do i3
//! (`exec foot`, `focus left`, `workspace 2`...).

use std::fmt;

/// Modificadores de uma combinação.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Mods {
    pub logo: bool,
    pub alt: bool,
    pub ctrl: bool,
    pub shift: bool,
}

/// Uma combinação de teclas. `key == None` = só o modificador, tocado e solto
/// sozinho (como a tecla Windows abrindo o menu Iniciar).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Combo {
    pub mods: Mods,
    /// Nome do keysym do xkb (`Return`, `q`, `Left`, `semicolon`, `F4`...).
    pub key: Option<String>,
}

impl Combo {
    /// Lê `Mod4+Shift+q`. `Mod`/`$mod` viram a tecla modificadora principal
    /// (`general.mod`, normalmente `Mod4`).
    pub fn parse(s: &str, main_mod: &str) -> Result<Self, String> {
        let mut mods = Mods::default();
        let mut key = None;
        let parts: Vec<&str> = s.split('+').map(str::trim).collect();
        if parts.iter().any(|p| p.is_empty()) {
            return Err(format!("invalid key combination '{s}'"));
        }
        for (i, part) in parts.iter().enumerate() {
            let resolved = match part.to_ascii_lowercase().as_str() {
                "mod" | "$mod" => main_mod.to_string(),
                _ => part.to_string(),
            };
            if !set_mod(&mut mods, &resolved) {
                if i != parts.len() - 1 {
                    return Err(format!("unknown modifier '{part}' in '{s}'"));
                }
                // Letras sempre em minúsculas: Shift é o modificador que diz se é maiúscula.
                key = Some(if resolved.chars().count() == 1 {
                    resolved.to_lowercase()
                } else {
                    resolved
                });
            }
        }
        if key.is_none() && mods == Mods::default() {
            return Err(format!("empty key combination '{s}'"));
        }
        Ok(Self { mods, key })
    }
}

fn set_mod(m: &mut Mods, name: &str) -> bool {
    match name.to_ascii_lowercase().as_str() {
        "mod4" | "super" | "logo" | "win" => m.logo = true,
        "mod1" | "alt" => m.alt = true,
        "ctrl" | "control" => m.ctrl = true,
        "shift" => m.shift = true,
        _ => return false,
    }
    true
}

impl fmt::Display for Combo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts = Vec::new();
        if self.mods.logo {
            parts.push("Mod4");
        }
        if self.mods.ctrl {
            parts.push("Ctrl");
        }
        if self.mods.alt {
            parts.push("Mod1");
        }
        if self.mods.shift {
            parts.push("Shift");
        }
        if let Some(k) = &self.key {
            parts.push(k);
        }
        f.write_str(&parts.join("+"))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Split {
    Horizontal,
    Vertical,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout {
    SplitH,
    SplitV,
    Stacking,
    Tabbed,
    ToggleSplit,
    ToggleAll,
}

/// Alvo de `layout_mode`: o modo do gerenciador inteiro.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModeArg {
    Float,
    Tiling,
    Toggle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resize {
    Grow,
    Shrink,
}

/// Volume das teclas de som (`volume up`, `volume down`, `volume mute`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeArg {
    Up,
    Down,
    Mute,
}

/// Teclas de mídia (`media play_pause`...), mandadas ao player ativo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaArg {
    PlayPause,
    Pause,
    Next,
    Prev,
    Stop,
}

/// Subir ou descer (o brilho: `brightness up`, `brightness down`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepArg {
    Up,
    Down,
}

/// O que as teclas de print capturam (`screenshot screen`, ...), como no Windows 10.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenshotArg {
    /// Todos os monitores para a área de transferência (PrtSc).
    Screen,
    /// Todos os monitores num arquivo em `~/Pictures/Screenshots` (Win+PrtSc).
    Save,
    /// A janela ativa para a área de transferência (Alt+PrtSc).
    Window,
    /// O recorte de tela (Win+Shift+S).
    Snip,
}

/// Modo dos atalhos do i3: o normal ou o de redimensionar (`mode resize`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum KeyMode {
    #[default]
    Default,
    Resize,
}

/// O que um atalho faz.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Roda um comando (`$terminal` vira o terminal configurado).
    Exec(String),
    /// Fecha a janela em foco (`kill` no i3, `Alt+F4` no Windows).
    Kill,
    Reload,
    Restart,
    Exit,
    Focus(Dir),
    FocusParent,
    FocusChild,
    /// Alterna o foco entre flutuantes e lado a lado (`focus mode_toggle`).
    FocusModeToggle,
    Move(Dir),
    Split(Split),
    Layout(Layout),
    FullscreenToggle,
    FloatingToggle,
    Workspace(String),
    WorkspaceNext,
    WorkspacePrev,
    MoveToWorkspace(String),
    /// Modo de atalhos (`mode resize`, `mode default`).
    Mode(KeyMode),
    /// Redimensiona no modo tiling (`resize grow width 10`).
    Resize {
        how: Resize,
        width: bool,
        amount: i32,
    },
    /// Troca o modo do gerenciador: float (Windows 10) ou tiling (i3).
    LayoutMode(ModeArg),
    MaximizeToggle,
    Minimize,
    /// `Super+Down` do Windows: tira do maximizado; se já não estiver, minimiza.
    MinimizeOrRestore,
    Snap(Dir),
    ShowDesktop,
    SwitchWindow {
        forward: bool,
    },
    StartMenu,
    Lock,
    /// Teclas de som: subir, descer, mudo.
    Volume(VolumeArg),
    /// Mudo do microfone.
    MicMute,
    /// Teclas de mídia.
    Media(MediaArg),
    /// Teclas de brilho.
    Brightness(StepArg),
    /// Teclas de print e recorte de tela.
    Screenshot(ScreenshotArg),
    /// Não faz nada (útil para desligar um atalho padrão sem apagar a linha).
    Nop,
}

impl Action {
    pub fn parse(s: &str) -> Result<Self, String> {
        let s = s.trim();
        let (head, rest) = match s.split_once(char::is_whitespace) {
            Some((h, r)) => (h, r.trim()),
            None => (s, ""),
        };
        let words: Vec<&str> = rest.split_whitespace().collect();
        let bad = || format!("invalid action '{s}'");
        let dir = |w: &str| match w {
            "left" => Ok(Dir::Left),
            "right" => Ok(Dir::Right),
            "up" => Ok(Dir::Up),
            "down" => Ok(Dir::Down),
            _ => Err(bad()),
        };
        let none = |a: Action| if rest.is_empty() { Ok(a) } else { Err(bad()) };
        match head {
            "exec" if !rest.is_empty() => Ok(Action::Exec(rest.to_string())),
            "kill" | "close" => none(Action::Kill),
            "reload" => none(Action::Reload),
            "restart" => none(Action::Restart),
            "exit" => none(Action::Exit),
            "nop" => Ok(Action::Nop),
            "focus" => match words.as_slice() {
                ["parent"] => Ok(Action::FocusParent),
                ["child"] => Ok(Action::FocusChild),
                ["mode_toggle"] => Ok(Action::FocusModeToggle),
                [d] => Ok(Action::Focus(dir(d)?)),
                _ => Err(bad()),
            },
            "move" => match words.as_slice() {
                ["container" | "window", "to", "workspace", ws]
                | ["container" | "window", "to", "workspace", "number", ws] => {
                    Ok(Action::MoveToWorkspace(ws.to_string()))
                }
                [d] => Ok(Action::Move(dir(d)?)),
                _ => Err(bad()),
            },
            "split" => match words.as_slice() {
                ["h"] | ["horizontal"] => Ok(Action::Split(Split::Horizontal)),
                ["v"] | ["vertical"] => Ok(Action::Split(Split::Vertical)),
                ["t"] | ["toggle"] => Ok(Action::Split(Split::Toggle)),
                _ => Err(bad()),
            },
            "layout" => match words.as_slice() {
                ["splith"] => Ok(Action::Layout(Layout::SplitH)),
                ["splitv"] => Ok(Action::Layout(Layout::SplitV)),
                ["stacking"] => Ok(Action::Layout(Layout::Stacking)),
                ["tabbed"] => Ok(Action::Layout(Layout::Tabbed)),
                ["toggle", "split"] => Ok(Action::Layout(Layout::ToggleSplit)),
                ["toggle", "all"] | ["toggle"] => Ok(Action::Layout(Layout::ToggleAll)),
                _ => Err(bad()),
            },
            "fullscreen" => match words.as_slice() {
                [] | ["toggle"] => Ok(Action::FullscreenToggle),
                _ => Err(bad()),
            },
            "floating" => match words.as_slice() {
                [] | ["toggle"] => Ok(Action::FloatingToggle),
                _ => Err(bad()),
            },
            "workspace" => match words.as_slice() {
                ["next"] => Ok(Action::WorkspaceNext),
                ["prev"] => Ok(Action::WorkspacePrev),
                ["number", n] => Ok(Action::Workspace(n.to_string())),
                [ws] => Ok(Action::Workspace(ws.to_string())),
                _ => Err(bad()),
            },
            "mode" => match words.as_slice() {
                [m] => match m.trim_matches('"') {
                    "default" => Ok(Action::Mode(KeyMode::Default)),
                    "resize" => Ok(Action::Mode(KeyMode::Resize)),
                    _ => Err(format!(
                        "unknown mode in '{s}' (clover has 'default' and 'resize')"
                    )),
                },
                _ => Err(bad()),
            },
            "resize" => match words.as_slice() {
                [how, what, n, ..] => {
                    let how = match *how {
                        "grow" => Resize::Grow,
                        "shrink" => Resize::Shrink,
                        _ => return Err(bad()),
                    };
                    let width = match *what {
                        "width" => true,
                        "height" => false,
                        _ => return Err(bad()),
                    };
                    let amount = n.parse().map_err(|_| bad())?;
                    Ok(Action::Resize { how, width, amount })
                }
                _ => Err(bad()),
            },
            "layout_mode" => match words.as_slice() {
                ["float"] => Ok(Action::LayoutMode(ModeArg::Float)),
                ["tiling"] => Ok(Action::LayoutMode(ModeArg::Tiling)),
                [] | ["toggle"] => Ok(Action::LayoutMode(ModeArg::Toggle)),
                _ => Err(bad()),
            },
            "maximize" => match words.as_slice() {
                [] | ["toggle"] => Ok(Action::MaximizeToggle),
                _ => Err(bad()),
            },
            "minimize" => none(Action::Minimize),
            "minimize_or_restore" => none(Action::MinimizeOrRestore),
            "snap" => match words.as_slice() {
                [d] => Ok(Action::Snap(dir(d)?)),
                _ => Err(bad()),
            },
            "show_desktop" => none(Action::ShowDesktop),
            "switch_window" => match words.as_slice() {
                [] | ["next"] => Ok(Action::SwitchWindow { forward: true }),
                ["prev"] => Ok(Action::SwitchWindow { forward: false }),
                _ => Err(bad()),
            },
            "start_menu" => none(Action::StartMenu),
            "lock" => none(Action::Lock),
            "volume" => match words.as_slice() {
                ["up"] => Ok(Action::Volume(VolumeArg::Up)),
                ["down"] => Ok(Action::Volume(VolumeArg::Down)),
                ["mute"] => Ok(Action::Volume(VolumeArg::Mute)),
                _ => Err(bad()),
            },
            "mic" => match words.as_slice() {
                ["mute"] => Ok(Action::MicMute),
                _ => Err(bad()),
            },
            "media" => match words.as_slice() {
                ["play_pause"] => Ok(Action::Media(MediaArg::PlayPause)),
                ["pause"] => Ok(Action::Media(MediaArg::Pause)),
                ["next"] => Ok(Action::Media(MediaArg::Next)),
                ["prev"] => Ok(Action::Media(MediaArg::Prev)),
                ["stop"] => Ok(Action::Media(MediaArg::Stop)),
                _ => Err(bad()),
            },
            "brightness" => match words.as_slice() {
                ["up"] => Ok(Action::Brightness(StepArg::Up)),
                ["down"] => Ok(Action::Brightness(StepArg::Down)),
                _ => Err(bad()),
            },
            "screenshot" => match words.as_slice() {
                ["screen"] => Ok(Action::Screenshot(ScreenshotArg::Screen)),
                ["save"] => Ok(Action::Screenshot(ScreenshotArg::Save)),
                ["window"] => Ok(Action::Screenshot(ScreenshotArg::Window)),
                ["snip"] => Ok(Action::Screenshot(ScreenshotArg::Snip)),
                _ => Err(bad()),
            },
            _ => Err(bad()),
        }
    }

    /// As ações das teclas de som, mídia e brilho: funcionam também com a tela
    /// bloqueada e na tela de login (como no Windows 10).
    pub fn works_when_locked(&self) -> bool {
        matches!(
            self,
            Action::Volume(_) | Action::MicMute | Action::Media(_) | Action::Brightness(_)
        )
    }

    /// Segurar a tecla repete a ação (subir e descer volume e brilho; o mudo e a
    /// mídia não: repetir o mudo ligaria e desligaria sem parar).
    pub fn repeats(&self) -> bool {
        matches!(
            self,
            Action::Volume(VolumeArg::Up | VolumeArg::Down) | Action::Brightness(_)
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn combo_parse() {
        let c = Combo::parse("Mod4+Shift+Q", "Mod4").unwrap();
        assert!(c.mods.logo && c.mods.shift && !c.mods.alt && !c.mods.ctrl);
        assert_eq!(c.key.as_deref(), Some("q"));

        let c = Combo::parse("$mod+Return", "Mod1").unwrap();
        assert!(c.mods.alt && !c.mods.logo);
        assert_eq!(c.key.as_deref(), Some("Return"));

        let c = Combo::parse("Alt+F4", "Mod4").unwrap();
        assert!(c.mods.alt);
        assert_eq!(c.key.as_deref(), Some("F4"));

        // Só o modificador: tocar e soltar.
        let c = Combo::parse("Mod4", "Mod4").unwrap();
        assert!(c.mods.logo && c.key.is_none());

        assert!(Combo::parse("Hyper+x", "Mod4").is_err());
        assert!(Combo::parse("Mod4++x", "Mod4").is_err());
        assert!(Combo::parse("", "Mod4").is_err());
    }

    #[test]
    fn combo_display() {
        let c = Combo::parse("shift+ctrl+mod4+a", "Mod4").unwrap();
        assert_eq!(c.to_string(), "Mod4+Ctrl+Shift+a");
    }

    #[test]
    fn hardware_key_actions() {
        assert_eq!(Action::parse("volume up").unwrap(), Action::Volume(VolumeArg::Up));
        assert_eq!(
            Action::parse("volume mute").unwrap(),
            Action::Volume(VolumeArg::Mute)
        );
        assert_eq!(Action::parse("mic mute").unwrap(), Action::MicMute);
        assert_eq!(
            Action::parse("media play_pause").unwrap(),
            Action::Media(MediaArg::PlayPause)
        );
        assert_eq!(
            Action::parse("media prev").unwrap(),
            Action::Media(MediaArg::Prev)
        );
        assert_eq!(
            Action::parse("brightness down").unwrap(),
            Action::Brightness(StepArg::Down)
        );
        assert!(Action::parse("volume").is_err());
        assert!(Action::parse("volume loud").is_err());
        assert!(Action::parse("media rewind").is_err());
        assert!(Action::parse("brightness up 10").is_err());
        assert!(Action::parse("mic").is_err());
    }

    #[test]
    fn locked_and_repeat() {
        let parse = |s: &str| Action::parse(s).unwrap();
        assert!(parse("volume mute").works_when_locked());
        assert!(parse("media next").works_when_locked());
        assert!(parse("brightness up").works_when_locked());
        assert!(!parse("lock").works_when_locked());
        assert!(!parse("exec foot").works_when_locked());

        assert!(parse("volume up").repeats());
        assert!(parse("brightness down").repeats());
        assert!(!parse("volume mute").repeats());
        assert!(!parse("mic mute").repeats());
        assert!(!parse("media play_pause").repeats());
    }

    #[test]
    fn action_parse() {
        assert_eq!(
            Action::parse("exec foot -e htop").unwrap(),
            Action::Exec("foot -e htop".into())
        );
        assert_eq!(Action::parse("focus left").unwrap(), Action::Focus(Dir::Left));
        assert_eq!(Action::parse("focus parent").unwrap(), Action::FocusParent);
        assert_eq!(
            Action::parse("move container to workspace 3").unwrap(),
            Action::MoveToWorkspace("3".into())
        );
        assert_eq!(
            Action::parse("layout toggle split").unwrap(),
            Action::Layout(Layout::ToggleSplit)
        );
        assert_eq!(Action::parse("split v").unwrap(), Action::Split(Split::Vertical));
        assert_eq!(
            Action::parse("workspace number 10").unwrap(),
            Action::Workspace("10".into())
        );
        assert_eq!(
            Action::parse("resize shrink width 10 px or 10 ppt").unwrap(),
            Action::Resize {
                how: Resize::Shrink,
                width: true,
                amount: 10
            }
        );
        assert_eq!(
            Action::parse("mode \"resize\"").unwrap(),
            Action::Mode(KeyMode::Resize)
        );
        assert_eq!(
            Action::parse("layout_mode toggle").unwrap(),
            Action::LayoutMode(ModeArg::Toggle)
        );
        assert_eq!(
            Action::parse("switch_window prev").unwrap(),
            Action::SwitchWindow { forward: false }
        );
        assert_eq!(
            Action::parse("screenshot snip").unwrap(),
            Action::Screenshot(ScreenshotArg::Snip)
        );
        assert!(Action::parse("screenshot").is_err());
        assert!(Action::parse("exec").is_err());
        assert!(Action::parse("focus sideways").is_err());
        assert!(Action::parse("kill now").is_err());
        assert!(Action::parse("fly").is_err());
        assert!(Action::parse("mode party").is_err());
    }
}
