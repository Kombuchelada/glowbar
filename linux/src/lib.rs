//! Glowbar for Linux: controls the LED light bar on AORUS FO-series monitors over USB HID.
//!
//! - [`protocol`] builds the reports and parses the info reply. Pure, no I/O.
//! - [`controller`] runs a session over anything that can carry feature reports.
//! - [`hidraw`] finds the controller in sysfs and carries the reports over `/dev/hidraw*`.
//! - [`settings`] keeps the saved settings in a file.
//! - [`restore`] decides when a controller is due the saved settings, and [`watch`] tells it
//!   when device nodes come and go. Together they are `glowbar daemon`.
//! - [`cli`] parses the command line.

pub mod cli;
pub mod controller;
pub mod hidraw;
pub mod protocol;
pub mod restore;
pub mod settings;
pub mod watch;
