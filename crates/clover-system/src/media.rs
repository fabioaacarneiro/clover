//! Tocar, pausar e pular faixas no player ativo, pelo `playerctl` (ele fala o MPRIS,
//! o padrão do D-Bus que players como Firefox, Spotify e mpv seguem).
//!
//! Sem o `playerctl` ou sem player aberto, o comando só falha, e a falha é ignorada:
//! a tecla de mídia não tem o que fazer.

use crate::run;

/// Os comandos das teclas de mídia.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaCommand {
    PlayPause,
    Pause,
    Next,
    Previous,
    Stop,
}

/// O argumento do `playerctl` para cada comando.
pub fn playerctl_argument(command: MediaCommand) -> &'static str {
    match command {
        MediaCommand::PlayPause => "play-pause",
        MediaCommand::Pause => "pause",
        MediaCommand::Next => "next",
        MediaCommand::Previous => "previous",
        MediaCommand::Stop => "stop",
    }
}

/// Manda o comando ao player ativo. Devolve se deu certo.
pub fn command(command: MediaCommand) -> bool {
    run("playerctl", &[playerctl_argument(command)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments() {
        assert_eq!(playerctl_argument(MediaCommand::PlayPause), "play-pause");
        assert_eq!(playerctl_argument(MediaCommand::Previous), "previous");
        assert_eq!(playerctl_argument(MediaCommand::Stop), "stop");
    }
}
