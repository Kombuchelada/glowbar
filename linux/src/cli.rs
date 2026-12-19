//! The `glowbar` command line.

use crate::protocol::{Effect, LightingSettings, Rgb};

pub const USAGE: &str = "\
Usage:
  glowbar list                        Find lighting controllers (no USB traffic)
  glowbar info                        Query controller identity (read-only)
  glowbar set <effect> [options]      Apply an effect and save it
      --color RRGGBB   --speed 1-6   --brightness 1-10
  glowbar restore                     Send the saved settings again
  glowbar daemon                      Keep running, and send the saved settings every time
                                      the monitor connects or they change
  glowbar tray                        The same, with a tray icon to change them from
  glowbar app                         Open the Glowbar window, and start `glowbar tray` if
                                      nothing is sending the settings yet
  glowbar home-assistant              Check the connection to Home Assistant's broker
  glowbar effects                     List effect names";

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    List,
    Info,
    Set(LightingSettings),
    Restore,
    Daemon,
    Tray,
    App,
    HomeAssistant,
    Effects,
}

/// Parses the arguments after the program name. The error is the message to print.
pub fn parse(args: &[String]) -> Result<Command, String> {
    let (command, rest) = args.split_first().ok_or(USAGE)?;
    match command.as_str() {
        "set" => parse_set(rest).map(Command::Set),
        "list" | "info" | "restore" | "daemon" | "tray" | "app" | "home-assistant" | "effects" if !rest.is_empty() => {
            Err(format!("{command} takes no arguments\n{USAGE}"))
        }
        "list" => Ok(Command::List),
        "info" => Ok(Command::Info),
        "restore" => Ok(Command::Restore),
        "daemon" => Ok(Command::Daemon),
        "tray" => Ok(Command::Tray),
        "app" => Ok(Command::App),
        "home-assistant" => Ok(Command::HomeAssistant),
        "effects" => Ok(Command::Effects),
        _ => Err(USAGE.to_owned()),
    }
}

fn parse_set(args: &[String]) -> Result<LightingSettings, String> {
    let (name, options) = args.split_first().ok_or(USAGE)?;
    let effect = Effect::from_id(name).ok_or_else(|| format!("Unknown effect {name}; `glowbar effects` lists them"))?;
    let mut settings = LightingSettings::new(effect);
    let mut options = options.iter();
    while let Some(flag) = options.next() {
        if !matches!(flag.as_str(), "--color" | "--speed" | "--brightness") {
            return Err(format!("Unknown option {flag}\n{USAGE}"));
        }
        let value = options.next().ok_or_else(|| format!("{flag} needs a value"))?;
        match flag.as_str() {
            "--color" => settings.color = Rgb::from_hex(value).ok_or_else(|| format!("Invalid color {value}; use RRGGBB"))?,
            "--speed" => settings.speed = level(flag, value, LightingSettings::SPEED_MIN, LightingSettings::SPEED_MAX)?,
            _ => settings.brightness = level(flag, value, LightingSettings::BRIGHTNESS_MIN, LightingSettings::BRIGHTNESS_MAX)?,
        }
    }
    Ok(settings)
}

fn level(flag: &str, value: &str, min: u8, max: u8) -> Result<u8, String> {
    value
        .parse()
        .ok()
        .filter(|level| (min..=max).contains(level))
        .ok_or_else(|| format!("{flag} takes a number from {min} to {max}, not {value}"))
}
