//! The saved-settings file: what `glowbar set` writes is what the service later sends.

use std::fs;
use std::path::PathBuf;

use glowbar::protocol::{Effect, LightingSettings, Rgb};
use glowbar::settings;

/// A fresh, empty directory for one test, inside Cargo's target directory.
fn scratch(test: &str) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("settings").join(test);
    let _ = fs::remove_dir_all(&directory);
    directory
}

const BLUE_METEOR: LightingSettings =
    LightingSettings { effect: Effect::DoubleMeteor, color: Rgb { red: 0x00, green: 0x80, blue: 0xFF }, speed: 5, brightness: 7 };

#[test]
fn saved_settings_load_back_the_same() {
    // The directory doesn't exist yet, as on a first run.
    let path = scratch("round-trip").join("glowbar").join("settings.conf");
    assert_eq!(settings::load(&path).expect("no file is not an error"), None);

    settings::save(&path, &BLUE_METEOR).expect("save");
    assert_eq!(settings::load(&path).expect("load"), Some(BLUE_METEOR));

    let off = LightingSettings::new(Effect::Off);
    settings::save(&path, &off).expect("save over the old file");
    assert_eq!(settings::load(&path).expect("load"), Some(off));
}

#[test]
fn reads_a_file_written_by_hand() {
    let text = "\
# my light bar

  effect=doubleMeteor
color = #0080ff
speed   =   5
future-key = something a later version writes
";
    let expected = LightingSettings { brightness: 10, ..BLUE_METEOR };
    assert_eq!(settings::parse(text), Ok(expected));
    // A key that's left out keeps its default.
    assert_eq!(settings::parse("effect = off\n"), Ok(LightingSettings::new(Effect::Off)));
}

#[test]
fn a_value_it_cannot_use_is_an_error_that_names_the_line() {
    for bad_line in ["effect = sparkle", "color = orange", "speed = 0", "speed = fast", "brightness = 11", "effect meteor"] {
        let text = format!("# comment\neffect = meteor\n{bad_line}\n");
        let problem = settings::parse(&text).expect_err(bad_line);
        assert!(problem.starts_with("line 3:"), "{bad_line:?} gave {problem:?}");
    }
}

#[test]
fn a_file_it_cannot_use_is_an_error_not_missing_settings() {
    let path = scratch("bad-file").join("settings.conf");
    fs::create_dir_all(path.parent().expect("a parent")).expect("directory");
    fs::write(&path, "speed = 60\n").expect("write");
    assert!(settings::load(&path).is_err());
}

#[test]
fn turning_off_remembers_the_effect_that_was_showing() {
    let path = scratch("last-lit").join("settings.conf");
    // Nothing saved, so nothing was ever showing: Static is what turning on gives.
    assert_eq!(settings::last_lit_effect(&path), Effect::StaticColor);

    settings::save(&path, &BLUE_METEOR).expect("save");
    assert_eq!(settings::last_lit_effect(&path), Effect::DoubleMeteor);

    let off = LightingSettings { effect: Effect::Off, ..BLUE_METEOR };
    settings::save(&path, &off).expect("turn off");
    assert_eq!(settings::last_lit_effect(&path), Effect::DoubleMeteor);
    assert_eq!(settings::load(&path).expect("load"), Some(off));

    // Changed while off, such as the speed from Home Assistant: still remembered.
    settings::save(&path, &LightingSettings { speed: 2, ..off }).expect("save while off");
    assert_eq!(settings::last_lit_effect(&path), Effect::DoubleMeteor);

    // A newer effect replaces the remembered one.
    settings::save(&path, &LightingSettings { effect: Effect::Pulse, ..off }).expect("save");
    settings::save(&path, &off).expect("turn off again");
    assert_eq!(settings::last_lit_effect(&path), Effect::Pulse);

    // Turned off by hand in an editor, which leaves no note of what was showing.
    fs::write(&path, "effect = off\n").expect("edit");
    assert_eq!(settings::last_lit_effect(&path), Effect::StaticColor);
}
