//! The tray icon: a StatusNotifierItem whose menu changes the saved settings, and which opens
//! the application window when clicked. Choosing something in the menu only saves it; the service loop in this same process sees the file change and
//! sends it, so a controller that's slow to answer never freezes the menu.

use std::path::PathBuf;

use glowbar::icon;
use glowbar::menu::{self, Setting};
use glowbar::protocol::{Effect, LightingSettings};
use glowbar::settings;
use ksni::blocking::TrayMethods;

use crate::service::{self, State};

struct GlowbarTray {
    path: PathBuf,
    settings: LightingSettings,
    connected: bool,
    problem: Option<String>,
}

impl GlowbarTray {
    /// Picks up settings saved by someone else, such as `glowbar set`.
    fn reload(&mut self) {
        match service::saved_settings(&self.path) {
            Ok(Some(saved)) => self.settings = saved,
            Ok(None) => {}
            Err(unreadable) => self.problem = Some(unreadable),
        }
    }

    fn choose(&mut self, setting: Setting, option: usize) {
        let chosen = menu::choose(&self.settings, setting, option);
        match settings::save(&self.path, &chosen) {
            Ok(()) => self.settings = chosen,
            Err(error) => self.problem = Some(format!("Could not save the settings to {}: {error}", self.path.display())),
        }
    }

    #[cfg(feature = "window")]
    fn open_window(&mut self) {
        if let Err(error) = crate::app::open() {
            self.problem = Some(format!("Could not open the Glowbar window: {error}"));
        }
    }

    fn status(&self) -> String {
        self.problem.clone().unwrap_or_else(|| menu::menu(&self.settings, self.connected).status)
    }
}

impl ksni::Tray for GlowbarTray {
    // A left click opens the window. In a build without one it opens the menu, as a right
    // click does.
    const MENU_ON_ACTIVATE: bool = !cfg!(feature = "window");

    #[cfg(feature = "window")]
    fn activate(&mut self, _x: i32, _y: i32) {
        self.open_window();
    }

    fn id(&self) -> String {
        "glowbar".into()
    }

    fn title(&self) -> String {
        "Glowbar".into()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        icon::pixmaps(menu::is_lit(&self.settings, self.connected))
            .into_iter()
            .map(|pixmap| ksni::Icon { width: pixmap.size as i32, height: pixmap.size as i32, data: pixmap.argb })
            .collect()
    }

    fn tool_tip(&self) -> ksni::ToolTip {
        ksni::ToolTip { title: "Glowbar".into(), description: self.status(), ..Default::default() }
    }

    fn menu_about_to_show(&mut self) {
        self.reload();
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{MenuItem, RadioGroup, RadioItem, StandardItem, SubMenu};
        let model = menu::menu(&self.settings, self.connected);
        let mut items: Vec<MenuItem<Self>> = Vec::new();
        #[cfg(feature = "window")]
        items.push(StandardItem { label: "Open Glowbar".into(), activate: Box::new(Self::open_window), ..Default::default() }.into());
        items.extend([StandardItem { label: self.status(), enabled: false, ..Default::default() }.into(), MenuItem::Separator]);
        for group in model.groups {
            let setting = group.setting;
            let options = group.options.into_iter().map(|label| RadioItem { label, ..Default::default() }).collect();
            let choices = RadioGroup {
                selected: group.selected,
                select: Box::new(move |tray: &mut Self, option| tray.choose(setting, option)),
                options,
            };
            items.push(SubMenu { label: group.title, enabled: group.enabled, submenu: vec![choices.into()], ..Default::default() }.into());
        }
        items.extend([
            MenuItem::Separator,
            StandardItem {
                label: "Send Again".into(),
                // Saving the same settings is a change to the file, which the service sends.
                activate: Box::new(|tray: &mut Self| {
                    let option = Effect::ALL.iter().position(|&effect| effect == tray.settings.effect).unwrap_or(0);
                    tray.choose(Setting::Effect, option);
                }),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Quit".into(),
                activate: Box::new(|_| {
                    // The window goes too: quitting leaves nothing of Glowbar running.
                    #[cfg(feature = "window")]
                    crate::app::close();
                    std::process::exit(0)
                }),
                ..Default::default()
            }
            .into(),
        ]);
        items
    }

    fn watcher_offline(&self, reason: ksni::OfflineReason) -> bool {
        eprintln!("No system tray to show the icon in ({reason:?}); still sending the settings when the monitor connects.");
        true
    }
}

/// Shows the tray icon and runs the service until stopped.
pub fn run() -> Result<(), String> {
    let lock = service::become_the_service()?;
    let path = service::settings_path()?;
    let mut tray =
        GlowbarTray { path: path.clone(), settings: LightingSettings::new(Effect::StaticColor), connected: false, problem: None };
    tray.reload();
    // The panel's tray may start after this does at login, so don't give up if it isn't
    // there yet.
    let handle = tray.assume_sni_available(true).spawn().map_err(|error| format!("Could not start the tray icon: {error}"))?;
    service::run(&path, lock.as_ref(), |state: State| {
        handle.update(|tray| {
            tray.connected = state.connected;
            tray.problem = state.problem;
            tray.reload();
        });
    })
}
