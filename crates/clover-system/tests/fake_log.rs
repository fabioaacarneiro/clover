//! O modo de teste (`CLOVER_SYSTEM_BACKEND=fake`): as ações viram linhas em
//! `~/system.log` e o estado inventado muda. Fica num arquivo de teste à parte porque
//! mexe em variáveis de ambiente do processo (aqui só roda este teste).

use clover_system::{audio, brightness, media, power};

#[test]
fn actions_become_log_lines() {
    let home = tempfile::tempdir().unwrap();
    // Seguro: este arquivo de teste tem um teste só, então nenhuma outra thread lê o
    // ambiente ao mesmo tempo.
    unsafe {
        std::env::set_var("CLOVER_SYSTEM_BACKEND", "fake");
        std::env::set_var("HOME", home.path());
    }

    assert_eq!(brightness::brightness(), Some(50));
    assert!(brightness::set_brightness(70));
    assert_eq!(brightness::brightness(), Some(70));
    // Nunca 0%: a tela apagaria.
    assert!(brightness::set_brightness(0));
    assert_eq!(brightness::brightness(), Some(1));

    assert!(audio::set_volume(0.52));
    assert!(audio::toggle_mute());
    assert_eq!(audio::volume(), Some((0.52, true)));
    assert!(audio::toggle_mic_mute());
    assert!(media::command(media::MediaCommand::PlayPause));
    assert!(power::suspend());

    let log = std::fs::read_to_string(home.path().join("system.log")).unwrap();
    let expected = [
        "brightnessctl set 70%",
        "brightnessctl set 1%",
        "wpctl set-volume @DEFAULT_AUDIO_SINK@ 0.52",
        "wpctl set-mute @DEFAULT_AUDIO_SINK@ toggle",
        "wpctl set-mute @DEFAULT_AUDIO_SOURCE@ toggle",
        "playerctl play-pause",
        "systemctl suspend",
    ];
    for line in expected {
        assert!(log.contains(line), "faltou '{line}' em:\n{log}");
    }
}
