//! The tray menu: what it shows for the current settings and what choosing an option does.

use glowbar::menu::{COLOR_PRESETS, Group, Setting, choose, is_lit, menu};
use glowbar::protocol::{Effect, LightingSettings, Rgb};

const BLUE: Rgb = Rgb { red: 0, green: 80, blue: 255 };

fn group(settings: &LightingSettings, setting: Setting) -> Group {
    menu(settings, true).groups.into_iter().find(|group| group.setting == setting).expect("every setting has a group")
}

fn chosen(group: &Group) -> &str {
    &group.options[group.selected]
}

#[test]
fn each_group_shows_the_current_setting_as_its_choice() {
    let settings = LightingSettings { effect: Effect::DoubleMeteor, color: BLUE, speed: 6, brightness: 1 };
    let shown: Vec<(String, String)> =
        menu(&settings, true).groups.iter().map(|group| (group.title.clone(), chosen(group).to_owned())).collect();
    let expected = [
        ("Effect: Double Meteor", "Double Meteor"),
        ("Color: Blue", "Blue"),
        ("Speed: 6 (fastest)", "6 (fastest)"),
        ("Brightness: 15%", "15%"),
    ];
    assert_eq!(shown, expected.map(|(title, choice)| (title.to_owned(), choice.to_owned())));
}

#[test]
fn choosing_an_option_changes_that_setting_and_no_other() {
    let before = LightingSettings { effect: Effect::Meteor, color: BLUE, speed: 3, brightness: 5 };
    let pick = |setting, label: &str| {
        let option =
            group(&before, setting).options.iter().position(|option| option == label).unwrap_or_else(|| panic!("no option {label}"));
        choose(&before, setting, option)
    };

    assert_eq!(pick(Setting::Effect, "Off"), LightingSettings { effect: Effect::Off, ..before });
    assert_eq!(pick(Setting::Effect, "Wave"), LightingSettings { effect: Effect::RainbowWave, ..before });
    assert_eq!(pick(Setting::Color, "Pink"), LightingSettings { color: Rgb { red: 255, green: 0, blue: 160 }, ..before });
    assert_eq!(pick(Setting::Speed, "1 (slowest)"), LightingSettings { speed: 1, ..before });
    assert_eq!(pick(Setting::Speed, "6 (fastest)"), LightingSettings { speed: 6, ..before });
    assert_eq!(pick(Setting::Brightness, "100%"), LightingSettings { brightness: 10, ..before });
    assert_eq!(pick(Setting::Brightness, "15%"), LightingSettings { brightness: 1, ..before });
}

#[test]
fn every_option_shown_selects_itself() {
    // Whatever is chosen, the menu built from the result shows that option selected.
    let start = LightingSettings::new(Effect::Meteor);
    for setting in [Setting::Effect, Setting::Color, Setting::Speed, Setting::Brightness] {
        for option in 0..group(&start, setting).options.len() {
            let after = choose(&start, setting, option);
            assert_eq!(group(&after, setting).selected, option, "{setting:?} option {option}");
        }
    }
}

#[test]
fn a_color_that_is_not_a_preset_is_shown_as_custom_and_kept() {
    let teal = Rgb { red: 0x12, green: 0xAB, blue: 0x34 };
    let settings = LightingSettings { color: teal, ..LightingSettings::new(Effect::StaticColor) };

    let colors = group(&settings, Setting::Color);
    assert_eq!(chosen(&colors), "Custom (#12AB34)");
    assert_eq!(colors.options.len(), COLOR_PRESETS.len() + 1);
    assert_eq!(choose(&settings, Setting::Color, colors.selected), settings);
}

#[test]
fn settings_the_effect_does_not_use_are_greyed_out() {
    let enabled = |effect| {
        let settings = LightingSettings::new(effect);
        [Setting::Effect, Setting::Color, Setting::Speed, Setting::Brightness].map(|setting| group(&settings, setting).enabled)
    };
    assert_eq!(enabled(Effect::StaticColor), [true, true, false, true]);
    assert_eq!(enabled(Effect::Pulse), [true, true, true, false]);
    assert_eq!(enabled(Effect::ColorCycle), [true, false, true, true]);
    assert_eq!(enabled(Effect::Off), [true, false, false, false]);
}

#[test]
fn the_status_line_and_the_icon_follow_the_monitor_and_the_effect() {
    let meteor = LightingSettings::new(Effect::Meteor);
    let off = LightingSettings::new(Effect::Off);

    assert_eq!(menu(&meteor, true).status, "Monitor connected");
    assert_eq!(menu(&meteor, false).status, "No monitor connected");
    assert_eq!([is_lit(&meteor, true), is_lit(&off, true), is_lit(&meteor, false)], [true, false, false]);
}
