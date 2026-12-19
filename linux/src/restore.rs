//! Sends the saved settings to a controller every time it appears, with a few quick retries.
//!
//! The controller forgets its effect whenever the monitor cuts power to its USB section, and
//! it may not answer in the first moments after it comes back; see
//! docs/adr/0004-restore-on-every-connect.md.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::hidraw::ControllerNode;

/// How long to wait between tries.
pub const RETRY_INTERVAL: Duration = Duration::from_millis(250);
/// How many times to try again after the first try fails.
pub const RETRIES: u32 = 4;

/// Something that happened to a device node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeEvent {
    Appeared(PathBuf),
    Removed(PathBuf),
    /// Its owner, mode or access list changed, as when udev hands it to the logged-in user.
    PermissionsChanged(PathBuf),
}

enum Progress {
    Restored,
    /// `retries_left` counts the try due at `next_try`.
    Retrying {
        retries_left: u32,
        next_try: Instant,
    },
    GaveUp,
}

/// Tracks which connected controllers have had the saved settings since they appeared.
#[derive(Default)]
pub struct Restorer {
    progress: BTreeMap<PathBuf, Progress>,
}

impl Restorer {
    pub fn new() -> Restorer {
        Restorer::default()
    }

    /// Takes in an event from the device directory. Follow it with [`Restorer::run`].
    pub fn note(&mut self, event: &NodeEvent) {
        match event {
            // A controller that left and came back under the same name is a new one.
            NodeEvent::Appeared(path) | NodeEvent::Removed(path) => {
                self.progress.remove(path);
            }
            // A node that couldn't be opened may open now, so start over on it.
            NodeEvent::PermissionsChanged(path) => {
                if !matches!(self.progress.get(path), Some(Progress::Restored) | None) {
                    self.progress.remove(path);
                }
            }
        }
    }

    /// Calls `restore` for each controller in `present` that is new or due another try, and
    /// returns when to call this again, if any try is still to come.
    pub fn run<E>(
        &mut self,
        now: Instant,
        present: &[ControllerNode],
        mut restore: impl FnMut(&ControllerNode) -> Result<(), E>,
    ) -> Option<Instant> {
        self.progress.retain(|path, _| present.iter().any(|node| &node.path == path));
        for node in present {
            let retries_left = match self.progress.get(&node.path) {
                None => RETRIES,
                Some(Progress::Retrying { retries_left, next_try }) if *next_try <= now => retries_left - 1,
                Some(_) => continue,
            };
            let progress = match restore(node) {
                Ok(()) => Progress::Restored,
                Err(_) if retries_left == 0 => Progress::GaveUp,
                Err(_) => Progress::Retrying { retries_left, next_try: now + RETRY_INTERVAL },
            };
            self.progress.insert(node.path.clone(), progress);
        }
        self.progress
            .values()
            .filter_map(|progress| match progress {
                Progress::Retrying { next_try, .. } => Some(*next_try),
                _ => None,
            })
            .min()
    }
}
