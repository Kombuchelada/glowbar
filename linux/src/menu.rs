//! What the tray menu shows and what choosing something in it does, apart from any tray
//! library: four groups of options (effect, color, speed, brightness) under a status line.

use crate::protocol::{BRIGHTNESS_PERCENT, Effect, LightingSettings, Rgb};

/// The colors offered by name, the same ones as the Mac panel's swatches.
pub const COLOR_PRESETS: [(&str, Rgb); 9] = [
    ("White", Rgb { red: 255, green: 255, blue: 255 }),
    ("Red", Rgb { red: 255, green: 0, blue: 0 }),
    ("Orange", Rgb::ORANGE),
    ("Yellow", Rgb { red: 255, green: 200, blue: 0 }),
    ("Green", Rgb { red: 0, green: 255, blue: 0 }),
    ("Cyan", Rgb { red: 0, green: 255, blue: 255 }),
    ("Blue", Rgb { red: 0, green: 80, blue: 255 }),
    ("Purple", Rgb { red: 160, green: 0, blue: 255 }),
    ("Pink", Rgb { red: 255, green: 0, blue: 160 }),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Effect,
    Color,
    Speed,
    Brightness,
}

/// One setting: a submenu of options with one of them selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub setting: Setting,
    /// The submenu's label, which names the current choice: "Effect: Meteor".
    pub title: String,
    /// Off when the current effect doesn't use this setting.
    pub enabled: bool,
    pub options: Vec<String>,
    pub selected: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Menu {
    /// The first line: whether a monitor is connected.
    pub status: String,
    pub groups: Vec<Group>,
}

fn group(setting: Setting, name: &str, enabled: bool, options: Vec<String>, selected: usize) -> Group {
    Group { setting, title: format!("{name}: {}", options[selected]), enabled, options, selected }
}

/// The menu for these settings.
pub fn menu(settings: &LightingSettings, connected: bool) -> Menu {
    let effect = settings.effect;
    let effects = Effect::ALL.map(|effect| effect.display_name().to_owned()).to_vec();
    let effect_index = Effect::ALL.iter().position(|&other| other == effect).unwrap_or(0);

    let mut colors: Vec<String> = COLOR_PRESETS.iter().map(|(name, _)| (*name).to_owned()).collect();
    let color_index = COLOR_PRESETS.iter().position(|(_, color)| *color == settings.color).unwrap_or_else(|| {
        // A color set some other way, such as `glowbar set --color`.
        let Rgb { red, green, blue } = settings.color;
        colors.push(format!("Custom (#{red:02X}{green:02X}{blue:02X})"));
        colors.len() - 1
    });

    let speed = settings.speed.clamp(LightingSettings::SPEED_MIN, LightingSettings::SPEED_MAX);
    let speeds = (LightingSettings::SPEED_MIN..=LightingSettings::SPEED_MAX)
        .map(|level| match level {
            LightingSettings::SPEED_MIN => format!("{level} (slowest)"),
            LightingSettings::SPEED_MAX => format!("{level} (fastest)"),
            _ => level.to_string(),
        })
        .collect();

    let brightness = settings.brightness.clamp(LightingSettings::BRIGHTNESS_MIN, LightingSettings::BRIGHTNESS_MAX);
    let brightnesses = BRIGHTNESS_PERCENT.iter().map(|percent| format!("{percent}%")).collect();

    Menu {
        status: if connected { "Monitor connected" } else { "No monitor connected" }.to_owned(),
        groups: vec![
            group(Setting::Effect, "Effect", true, effects, effect_index),
            group(Setting::Color, "Color", effect.uses_color(), colors, color_index),
            group(Setting::Speed, "Speed", effect.uses_speed(), speeds, usize::from(speed - 1)),
            group(Setting::Brightness, "Brightness", effect.uses_brightness(), brightnesses, usize::from(brightness - 1)),
        ],
    }
}

/// The settings after choosing option number `option` of `setting` in [`menu`]. An option
/// that isn't there, or the "Custom" color, changes nothing.
pub fn choose(settings: &LightingSettings, setting: Setting, option: usize) -> LightingSettings {
    let mut chosen = *settings;
    match setting {
        Setting::Effect => chosen.effect = Effect::ALL.get(option).copied().unwrap_or(chosen.effect),
        Setting::Color => chosen.color = COLOR_PRESETS.get(option).map_or(chosen.color, |(_, color)| *color),
        Setting::Speed if option < usize::from(LightingSettings::SPEED_MAX) => chosen.speed = option as u8 + 1,
        Setting::Brightness if option < usize::from(LightingSettings::BRIGHTNESS_MAX) => chosen.brightness = option as u8 + 1,
        Setting::Speed | Setting::Brightness => {}
    }
    chosen
}

/// Whether the light bar is showing something: the tray icon is filled when it is.
pub fn is_lit(settings: &LightingSettings, connected: bool) -> bool {
    connected && settings.effect != Effect::Off
}
