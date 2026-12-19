//! A session with one lighting controller: identify it, check its firmware, then send effects.

use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::protocol::{self, ControllerInfo, LightingSettings, REPORT_ID, Report};

/// Carries feature reports to and from one controller. `hidraw::HidrawDevice` is the real one;
/// tests supply their own, so nothing under test reaches a monitor.
pub trait FeatureReports {
    /// Sends one feature report (SetFeature).
    fn set_feature(&mut self, report: &Report) -> io::Result<()>;
    /// Reads the feature report with this ID (GetFeature). The reply starts with the ID.
    fn get_feature(&mut self, report_id: u8) -> io::Result<Vec<u8>>;
}

#[derive(Debug)]
pub enum LightingError {
    NoController,
    /// The device node exists but this user may not open it.
    PermissionDenied(PathBuf),
    /// A transfer failed during the named step.
    Io(&'static str, io::Error),
    BadReply,
    /// The firmware version of a controller that doesn't take the FO-series command set.
    UnsupportedFirmware(String),
}

impl fmt::Display for LightingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LightingError::NoController => write!(
                f,
                "No compatible monitor lighting controller found. Connect the monitor's USB upstream cable (USB-C or USB-B) to this computer."
            ),
            LightingError::PermissionDenied(path) => write!(
                f,
                "No permission to open {}. Install the udev rule that lets you use the controller: see docs/LINUX.md.",
                path.display()
            ),
            LightingError::Io(step, error) => write!(f, "USB transfer failed during {step}: {error}."),
            LightingError::BadReply => write!(f, "The lighting controller returned an unexpected reply."),
            LightingError::UnsupportedFirmware(version) => {
                write!(f, "Controller firmware {version} does not use the FO-series command set; Glowbar only drives FO-series monitors.")
            }
        }
    }
}

impl std::error::Error for LightingError {}

/// One lighting controller and the state of its session.
pub struct Controller<T> {
    transport: T,
    prepared: bool,
}

impl<T: FeatureReports> Controller<T> {
    pub fn new(transport: T) -> Controller<T> {
        Controller { transport, prepared: false }
    }

    fn send(&mut self, report: Report, step: &'static str) -> Result<(), LightingError> {
        self.transport.set_feature(&report).map_err(|error| LightingError::Io(step, error))
    }

    /// The read-only identity query: SetFeature 0x60, then GetFeature.
    pub fn read_info(&mut self) -> Result<ControllerInfo, LightingError> {
        self.send(protocol::query_info_report(), "query info")?;
        let reply = self.transport.get_feature(REPORT_ID).map_err(|error| LightingError::Io("read info", error))?;
        ControllerInfo::parse(&reply).ok_or(LightingError::BadReply)
    }

    /// Shows `settings` on the light bar. The first call identifies the controller and sets
    /// the session up; it sends nothing more to firmware that isn't FO-series.
    pub fn apply(&mut self, settings: &LightingSettings) -> Result<(), LightingError> {
        if !self.prepared {
            let info = self.read_info()?;
            if !info.is_fo_series() {
                return Err(LightingError::UnsupportedFirmware(info.firmware_version()));
            }
            self.send(protocol::reset_report(), "reset")?;
            self.send(protocol::apply_report(), "apply")?;
            self.send(protocol::disable_strip_streaming_report(), "strip control")?;
            self.prepared = true;
        }
        self.send(protocol::effect_report(settings), "effect")?;
        self.send(protocol::apply_report(), "apply")
    }
}
