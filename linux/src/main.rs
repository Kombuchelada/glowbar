use std::process::ExitCode;

use glowbar::cli::{self, Command};
use glowbar::controller::{Controller, LightingError};
use glowbar::hidraw::{ControllerNode, HidrawDevice};
use glowbar::protocol::Effect;
use glowbar::settings;

#[cfg(feature = "window")]
mod app;
#[cfg(feature = "home-assistant")]
mod bridge;
mod service;
#[cfg(feature = "tray")]
mod tray;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match cli::parse(&args).and_then(run) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn first_controller() -> Result<ControllerNode, LightingError> {
    service::controllers()?.into_iter().next().ok_or(LightingError::NoController)
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Effects => {
            for effect in Effect::ALL {
                println!("{}\t{}", effect.id(), effect.display_name());
            }
        }
        Command::List => {
            let nodes = service::controllers().map_err(|error| error.to_string())?;
            if nodes.is_empty() {
                return Err(LightingError::NoController.to_string());
            }
            for node in nodes {
                println!("{}\t{}", node.path.display(), node.name);
            }
        }
        Command::Info => {
            let node = first_controller().map_err(|error| error.to_string())?;
            let info =
                HidrawDevice::open(&node).and_then(|device| Controller::new(device).read_info()).map_err(|error| error.to_string())?;
            let product = if info.product_string.is_empty() { &node.name } else { &info.product_string };
            println!("Product:     {product}");
            println!("Firmware:    {}", info.firmware_version());
            println!("FO series:   {}", if info.is_fo_series() { "yes" } else { "no" });
            println!("Chip ID:     0x{:x}", info.chip_id);
        }
        Command::Set(settings) => {
            // Saved first, so the settings count even with the monitor unplugged: the
            // service sends them when it connects.
            let path = service::settings_path()?;
            settings::save(&path, &settings).map_err(|error| format!("Could not save the settings to {}: {error}", path.display()))?;
            let name = settings.effect.display_name();
            match first_controller().and_then(|node| service::send(&node, &settings)) {
                Ok(()) => println!("Applied {name}"),
                Err(LightingError::NoController) => {
                    return Err(format!(
                        "{}\nSaved {name}; the Glowbar service sends it when the monitor connects.",
                        LightingError::NoController
                    ));
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        Command::Restore => {
            let Some(settings) = service::saved_settings(&service::settings_path()?)? else {
                return Err("No settings saved yet. `glowbar set` saves the settings it applies.".to_owned());
            };
            first_controller().and_then(|node| service::send(&node, &settings)).map_err(|error| error.to_string())?;
            println!("Applied {}", settings.effect.display_name());
        }
        Command::Daemon => {
            let lock = service::become_the_service()?;
            service::run(&service::settings_path()?, lock.as_ref(), |_| {})?;
        }
        #[cfg(feature = "tray")]
        Command::Tray => tray::run()?,
        #[cfg(feature = "window")]
        Command::App => app::run()?,
        #[cfg(not(feature = "window"))]
        Command::App => return Err("This build of glowbar has no window. `glowbar tray` and `glowbar set` change the settings.".to_owned()),
        #[cfg(feature = "home-assistant")]
        Command::HomeAssistant => println!("{}", bridge::check(&service::settings_path()?)?),
        #[cfg(not(feature = "home-assistant"))]
        Command::HomeAssistant => return Err("This build of glowbar has no Home Assistant support.".to_owned()),
        #[cfg(not(feature = "tray"))]
        Command::Tray => return Err("This build of glowbar has no tray icon. `glowbar daemon` is the service without one.".to_owned()),
    }
    Ok(())
}
