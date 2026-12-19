//! Glowbar for Linux: controls the LED light bar on AORUS FO-series monitors over USB HID.
//!
//! - [`protocol`] builds the reports and parses the info reply. Pure, no I/O.
//! - [`controller`] runs a session over anything that can carry feature reports.
//! - [`hidraw`] finds the controller in sysfs and carries the reports over `/dev/hidraw*`.
//! - [`cli`] parses the command line.

pub mod cli;
pub mod controller;
pub mod hidraw;
pub mod protocol;
