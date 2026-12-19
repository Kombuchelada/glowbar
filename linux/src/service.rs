//! The background service: sends the saved settings to the controller whenever it appears
//! and whenever they change. `glowbar daemon` is this alone; `glowbar tray` adds an icon.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use glowbar::controller::{Controller, LightingError};
use glowbar::hidraw::{self, ControllerNode, HidrawDevice};
use glowbar::lock::InstanceLock;
use glowbar::protocol::LightingSettings;
use glowbar::restore::{Failure, Restorer};
use glowbar::settings;
use glowbar::watch::{Event, Watcher};

pub fn controllers() -> Result<Vec<ControllerNode>, LightingError> {
    hidraw::find_controllers().map_err(|error| LightingError::Io("looking for controllers", error))
}

/// One session with one controller: open it, send the settings, close it.
pub fn send(node: &ControllerNode, settings: &LightingSettings) -> Result<(), LightingError> {
    Controller::new(HidrawDevice::open(node)?).apply(settings)
}

pub fn settings_path() -> Result<PathBuf, String> {
    settings::default_path().ok_or_else(|| "Can't tell where to keep settings: neither XDG_CONFIG_HOME nor HOME is set.".to_owned())
}

pub fn saved_settings(path: &Path) -> Result<Option<LightingSettings>, String> {
    settings::load(path).map_err(|error| format!("Could not read the saved settings: {error}"))
}

/// What the service last saw, for whoever shows it.
#[cfg_attr(not(feature = "tray"), allow(dead_code))]
pub struct State {
    pub connected: bool,
    /// Why the settings couldn't be sent, once the tries on a controller have stopped.
    pub problem: Option<String>,
}

/// Makes this process the one service, or says that another already is. Without
/// `XDG_RUNTIME_DIR` there is nowhere to keep the lock, and the service runs without one.
pub fn become_the_service() -> Result<Option<InstanceLock>, String> {
    let Some(runtime) = env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from) else { return Ok(None) };
    let path = runtime.join("glowbar.lock");
    match InstanceLock::acquire(&path) {
        Ok(Some(lock)) => Ok(Some(lock)),
        Ok(None) => Err("Glowbar is already running, as the tray icon or as the service.".to_owned()),
        Err(error) => Err(format!("Could not lock {}: {error}", path.display())),
    }
}

/// Runs until stopped. `report` hears about every change in what the service sees.
pub fn run(path: &Path, mut report: impl FnMut(State)) -> Result<(), String> {
    let watching = |error| format!("Could not watch for changes: {error}");
    // Watch first, then look: a controller that appears in between is seen twice, not missed.
    let mut watcher = Watcher::new(Path::new("/dev")).map_err(watching)?;
    if let Some(directory) = path.parent() {
        fs::create_dir_all(directory).map_err(|error| format!("Could not make {}: {error}", directory.display()))?;
    }
    watcher.watch_settings(path).map_err(watching)?;
    #[cfg(feature = "home-assistant")]
    let home_assistant = crate::bridge::Bridge::start(path);
    #[cfg(feature = "home-assistant")]
    watcher.watch_home_assistant(home_assistant.config_path()).map_err(watching)?;

    let mut restorer = Restorer::new();
    // Why the latest try failed. A failure is logged only once the tries on it have stopped:
    // a node that can't be opened yet is the normal start of every connect.
    let mut latest_problem = String::new();
    let mut problem = None;
    eprintln!("Watching for the monitor's lighting controller; settings are in {}", path.display());
    loop {
        let nodes = controllers().map_err(|error| error.to_string())?;
        let step = restorer.run(Instant::now(), &nodes, |node| {
            let failure = match saved_settings(path) {
                Ok(Some(settings)) => match send(node, &settings) {
                    Ok(()) => {
                        eprintln!("Sent {} to {}", settings.effect.display_name(), node.path.display());
                        problem = None;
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
            latest_problem = failure.1;
            Err(failure.0)
        });
        for node in step.gave_up {
            eprintln!("Could not restore the lighting on {}: {latest_problem}", node.display());
            problem = Some(latest_problem.clone());
        }
        if nodes.is_empty() {
            problem = None;
        }
        // Home Assistant shows the light as unavailable while nothing sent here would arrive.
        #[cfg(feature = "home-assistant")]
        home_assistant.monitor(!nodes.is_empty() && problem.is_none());
        report(State { connected: !nodes.is_empty(), problem: problem.clone() });

        let timeout = step.next_try.map(|at| at.saturating_duration_since(Instant::now()));
        for event in watcher.wait(timeout).map_err(watching)? {
            match event {
                Event::Node(event) => restorer.note(&event),
                Event::SettingsChanged => {
                    restorer.settings_changed();
                    #[cfg(feature = "home-assistant")]
                    home_assistant.settings_changed();
                }
                #[cfg(feature = "home-assistant")]
                Event::HomeAssistantChanged => home_assistant.config_changed(),
                #[cfg(not(feature = "home-assistant"))]
                Event::HomeAssistantChanged => {}
            }
        }
    }
}
