//! The saved lighting settings: what `glowbar set` last asked for, and what the service sends
//! whenever the monitor connects.
//!
//! The file is `key = value` lines, with `#` for comments:
//!
//! ```text
//! effect = meteor
//! color = FF4200
//! speed = 3
//! brightness = 10
//! ```

use std::env;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::protocol::{Effect, LightingSettings, Rgb};

/// `$XDG_CONFIG_HOME/glowbar/settings.conf`, or under `~/.config` when that isn't set.
pub fn default_path() -> Option<PathBuf> {
    let config = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(config.join("glowbar").join("settings.conf"))
}

/// The text of a settings file.
pub fn format(settings: &LightingSettings) -> String {
    let Rgb { red, green, blue } = settings.color;
    format!(
        "# Glowbar lighting settings. `glowbar set` rewrites this file.\n\
         effect = {}\ncolor = {red:02X}{green:02X}{blue:02X}\nspeed = {}\nbrightness = {}\n",
        settings.effect.id(),
        settings.speed,
        settings.brightness
    )
}

/// Reads the text of a settings file. A key that's left out keeps its default, and a key this
/// version doesn't know is skipped. The error names the line it's about.
pub fn parse(text: &str) -> Result<LightingSettings, String> {
    let mut settings = LightingSettings::new(Effect::StaticColor);
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let problem = |what: &str| format!("line {}: {what}", index + 1);
        let (key, value) = line.split_once('=').ok_or_else(|| problem("expected `key = value`"))?;
        let value = value.trim();
        match key.trim() {
            "effect" => settings.effect = Effect::from_id(value).ok_or_else(|| problem("unknown effect"))?,
            "color" => settings.color = Rgb::from_hex(value).ok_or_else(|| problem("color must be RRGGBB"))?,
            "speed" => {
                settings.speed = level(value, LightingSettings::SPEED_MIN, LightingSettings::SPEED_MAX)
                    .ok_or_else(|| problem("speed must be a number from 1 to 6"))?
            }
            "brightness" => {
                settings.brightness = level(value, LightingSettings::BRIGHTNESS_MIN, LightingSettings::BRIGHTNESS_MAX)
                    .ok_or_else(|| problem("brightness must be a number from 1 to 10"))?
            }
            _ => {}
        }
    }
    Ok(settings)
}

fn level(value: &str, min: u8, max: u8) -> Option<u8> {
    value.parse().ok().filter(|level| (min..=max).contains(level))
}

/// The saved settings, or `None` when nothing has been saved yet.
pub fn load(path: &Path) -> io::Result<Option<LightingSettings>> {
    let text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };
    parse(&text).map(Some).map_err(|problem| io::Error::new(io::ErrorKind::InvalidData, format!("{}: {problem}", path.display())))
}

/// Saves the settings, making the directory if needed. A reader sees the old file or the new
/// one, never half of either.
pub fn save(path: &Path, settings: &LightingSettings) -> io::Result<()> {
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory)?;
    }
    let partial = path.with_extension("conf.partial");
    fs::write(&partial, format(settings))?;
    fs::rename(&partial, path)
}
