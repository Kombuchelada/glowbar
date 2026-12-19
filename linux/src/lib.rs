//! Glowbar for Linux: controls the LED light bar on AORUS FO-series monitors over USB HID.
//!
//! - [`protocol`] builds the reports and parses the info reply. Pure, no I/O.
//! - [`controller`] runs a session over anything that can carry feature reports.
//! - [`hidraw`] finds the controller in sysfs and carries the reports over `/dev/hidraw*`.
//! - [`settings`] keeps the saved settings in a file.
//! - [`restore`] decides when a controller is due the saved settings, and [`watch`] tells it
//!   when device nodes come and go and when the settings change. [`lock`] keeps it to one
//!   process. Together they are the background service.
//! - [`menu`] and [`icon`] are the tray icon's menu and picture, apart from any tray library.
//! - [`home_assistant`] is the light bar as a Home Assistant device: the MQTT messages to
//!   publish and what the ones received ask for. Behind the `home-assistant` feature.
//! - [`window`] is what the application window shows and what using it changes, [`look`]
//!   is its typeface, icons and colors, and [`raster`] draws it. Behind the `window` feature.
//! - [`cli`] parses the command line.

pub mod cli;
pub mod controller;
pub mod hidraw;
#[cfg(feature = "home-assistant")]
pub mod home_assistant;
pub mod icon;
pub mod lock;
#[cfg(feature = "window")]
pub mod look;
pub mod menu;
pub mod protocol;
#[cfg(feature = "window")]
pub mod raster;
pub mod restore;
pub mod settings;
pub mod watch;
#[cfg(feature = "window")]
pub mod window;
