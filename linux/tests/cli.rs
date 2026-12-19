//! The command-line syntax in `cli::USAGE`.

use glowbar::cli::{Command, parse};
use glowbar::protocol::{Effect, LightingSettings, Rgb};

fn args(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_owned).collect()
}

#[test]
fn set_takes_an_effect_and_its_options_in_any_order() {
    let expected =
        LightingSettings { effect: Effect::DoubleMeteor, color: Rgb { red: 0x00, green: 0xFF, blue: 0x80 }, speed: 2, brightness: 7 };
    assert_eq!(parse(&args("set doubleMeteor --color 00FF80 --speed 2 --brightness 7")), Ok(Command::Set(expected)));
    assert_eq!(parse(&args("set doubleMeteor --brightness 7 --speed 2 --color #00ff80")), Ok(Command::Set(expected)));
}

#[test]
fn set_without_options_uses_the_defaults() {
    let expected = LightingSettings { effect: Effect::Off, color: Rgb { red: 0xFF, green: 0x42, blue: 0x00 }, speed: 3, brightness: 10 };
    assert_eq!(parse(&args("set off")), Ok(Command::Set(expected)));
}

#[test]
fn the_other_commands_take_no_arguments() {
    assert_eq!(parse(&args("list")), Ok(Command::List));
    assert_eq!(parse(&args("info")), Ok(Command::Info));
    assert_eq!(parse(&args("restore")), Ok(Command::Restore));
    assert_eq!(parse(&args("daemon")), Ok(Command::Daemon));
    assert_eq!(parse(&args("tray")), Ok(Command::Tray));
    assert_eq!(parse(&args("app")), Ok(Command::App));
    assert_eq!(parse(&args("home-assistant")), Ok(Command::HomeAssistant));
    assert_eq!(parse(&args("effects")), Ok(Command::Effects));
    assert!(parse(&args("info --color FF0000")).is_err());
    assert!(parse(&args("restore meteor")).is_err());
}

#[test]
fn rejects_what_it_cannot_apply_as_asked() {
    for line in [
        "",
        "glow",
        "set",
        "set sparkle",
        "set meteor --speed 7",
        "set meteor --speed 0",
        "set meteor --brightness 11",
        "set meteor --brightness bright",
        "set meteor --color orange",
        "set meteor --color 00FF8",
        "set meteor --color",
        "set meteor --colour 00FF80",
    ] {
        assert!(parse(&args(line)).is_err(), "`glowbar {line}` should be rejected");
    }
}
