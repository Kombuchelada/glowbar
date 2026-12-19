use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use glowbar::cli::{self, Command};
use glowbar::controller::{Controller, LightingError};
use glowbar::hidraw::{self, ControllerNode, HidrawDevice};
use glowbar::protocol::{Effect, LightingSettings};
use glowbar::restore::{Failure, Restorer};
use glowbar::settings;
use glowbar::watch::NodeWatcher;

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

fn controllers() -> Result<Vec<ControllerNode>, LightingError> {
    hidraw::find_controllers().map_err(|error| LightingError::Io("looking for controllers", error))
}

fn first_controller() -> Result<ControllerNode, LightingError> {
    controllers()?.into_iter().next().ok_or(LightingError::NoController)
}

/// One session with one controller: open it, send the settings, close it.
fn apply(node: &ControllerNode, settings: &LightingSettings) -> Result<(), LightingError> {
    Controller::new(HidrawDevice::open(node)?).apply(settings)
}

fn settings_path() -> Result<PathBuf, String> {
    settings::default_path().ok_or_else(|| "Can't tell where to keep settings: neither XDG_CONFIG_HOME nor HOME is set.".to_owned())
}

fn saved_settings(path: &Path) -> Result<Option<LightingSettings>, String> {
    settings::load(path).map_err(|error| format!("Could not read the saved settings: {error}"))
}

fn run(command: Command) -> Result<(), String> {
    match command {
        Command::Effects => {
            for effect in Effect::ALL {
                println!("{}\t{}", effect.id(), effect.display_name());
            }
        }
        Command::List => {
            let nodes = controllers().map_err(|error| error.to_string())?;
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
            // Saved first, so the settings count even with the monitor unplugged: `glowbar
            // daemon` sends them when it connects.
            let path = settings_path()?;
            settings::save(&path, &settings).map_err(|error| format!("Could not save the settings to {}: {error}", path.display()))?;
            let name = settings.effect.display_name();
            match first_controller().and_then(|node| apply(&node, &settings)) {
                Ok(()) => println!("Applied {name}"),
                Err(LightingError::NoController) => {
                    return Err(format!(
                        "{}\nSaved {name}; `glowbar daemon` sends it when the monitor connects.",
                        LightingError::NoController
                    ));
                }
                Err(error) => return Err(error.to_string()),
            }
        }
        Command::Restore => {
            let Some(settings) = saved_settings(&settings_path()?)? else {
                return Err("No settings saved yet. `glowbar set` saves the settings it applies.".to_owned());
            };
            first_controller().and_then(|node| apply(&node, &settings)).map_err(|error| error.to_string())?;
            println!("Applied {}", settings.effect.display_name());
        }
        Command::Daemon => daemon()?,
    }
    Ok(())
}

/// Runs until stopped, sending the saved settings to the controller every time it appears.
fn daemon() -> Result<(), String> {
    let path = settings_path()?;
    // Watch first, then look: a controller that appears in between is seen twice, not missed.
    let mut watcher = NodeWatcher::new(Path::new("/dev")).map_err(|error| format!("Could not watch /dev: {error}"))?;
    let mut restorer = Restorer::new();
    // Why the latest try failed. A failure is logged only once the tries on it have stopped:
    // a node that can't be opened yet is the normal start of every connect.
    let mut problem = String::new();
    eprintln!("Watching for the monitor's lighting controller; settings are in {}", path.display());
    loop {
        let nodes = controllers().map_err(|error| error.to_string())?;
        let step = restorer.run(Instant::now(), &nodes, |node| {
            let failure = match saved_settings(&path) {
                Ok(Some(settings)) => match apply(node, &settings) {
                    Ok(()) => {
                        eprintln!("Sent {} to {}", settings.effect.display_name(), node.path.display());
                        return Ok(());
                    }
                    Err(error @ LightingError::PermissionDenied(_)) => (Failure::NoPermission, error.to_string()),
                    Err(error) => (Failure::Other, error.to_string()),
                },
                Ok(None) => {
                    eprintln!("No settings saved yet, so nothing sent to {}", node.path.display());
                    return Ok(());
                }
                Err(unreadable) => (Failure::Other, unreadable),
            };
            problem = failure.1;
            Err(failure.0)
        });
        for node in step.gave_up {
            eprintln!("Could not restore the lighting on {}: {problem}", node.display());
        }
        let timeout = step.next_try.map(|at| at.saturating_duration_since(Instant::now()));
        for event in watcher.wait(timeout).map_err(|error| format!("Could not watch /dev: {error}"))? {
            restorer.note(&event);
        }
    }
}
