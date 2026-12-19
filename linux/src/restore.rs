//! Sends the saved settings to a controller every time it appears, with a few quick retries.
//!
//! The controller forgets its effect whenever the monitor cuts power to its USB section, and
//! it may not answer in the first moments after it comes back; see
//! docs/adr/0004-restore-on-every-connect.md.
//!
//! On Linux there is a second wait. A new device node belongs to root until udev hands it to
//! the logged-in user, which can take a few seconds when a whole hub of devices arrives at
//! once. Trying to open a node sends nothing to the controller, so those tries go on longer.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::hidraw::ControllerNode;

/// How long to wait between tries.
pub const RETRY_INTERVAL: Duration = Duration::from_millis(250);
/// How many times to try again after a try that reached the controller fails.
pub const RETRIES: u32 = 4;
/// How long to keep trying a node that this user may not open.
pub const PERMISSION_WAIT: Duration = Duration::from_secs(10);

/// Something that happened to a device node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NodeEvent {
    Appeared(PathBuf),
    Removed(PathBuf),
    /// Its owner, mode or access list changed, as when udev hands it to the logged-in user.
    PermissionsChanged(PathBuf),
}

/// Why a try to restore the settings failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The node couldn't be opened, so nothing was sent.
    NoPermission,
    /// Anything else, such as a controller that didn't answer.
    Other,
}

/// What [`Restorer::run`] did and what comes next.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Step {
    /// When to call `run` again, if any try is still to come.
    pub next_try: Option<Instant>,
    /// Controllers whose last try just failed. Nothing more is tried on them until they
    /// reappear or their permissions change.
    pub gave_up: Vec<PathBuf>,
}

enum Progress {
    Restored,
    /// `retries_left` counts the try due at `next_try`.
    Retrying {
        retries_left: u32,
        next_try: Instant,
    },
    /// The node can't be opened yet; tries go on until `give_up`.
    Locked {
        give_up: Instant,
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
            // A node that couldn't be opened may open now, so start over on it at once.
            NodeEvent::PermissionsChanged(path) => {
                if !matches!(self.progress.get(path), Some(Progress::Restored) | None) {
                    self.progress.remove(path);
                }
            }
        }
    }

    /// The saved settings changed, so every connected controller is due them again. Follow it
    /// with [`Restorer::run`].
    pub fn settings_changed(&mut self) {
        self.progress.clear();
    }

    /// Calls `restore` for each controller in `present` that is new or due another try.
    pub fn run(
        &mut self,
        now: Instant,
        present: &[ControllerNode],
        mut restore: impl FnMut(&ControllerNode) -> Result<(), Failure>,
    ) -> Step {
        self.progress.retain(|path, _| present.iter().any(|node| &node.path == path));
        let mut gave_up = Vec::new();
        for node in present {
            let before = self.progress.get(&node.path);
            let due = match before {
                None => true,
                Some(Progress::Retrying { next_try, .. } | Progress::Locked { next_try, .. }) => *next_try <= now,
                Some(Progress::Restored | Progress::GaveUp) => false,
            };
            if !due {
                continue;
            }
            let next_try = now + RETRY_INTERVAL;
            let progress = match (restore(node), before) {
                (Ok(()), _) => Progress::Restored,
                (Err(Failure::NoPermission), Some(Progress::Locked { give_up, .. })) if now >= *give_up => Progress::GaveUp,
                (Err(Failure::NoPermission), Some(Progress::Locked { give_up, .. })) => Progress::Locked { give_up: *give_up, next_try },
                (Err(Failure::NoPermission), _) => Progress::Locked { give_up: now + PERMISSION_WAIT, next_try },
                (Err(Failure::Other), Some(Progress::Retrying { retries_left: 1, .. })) => Progress::GaveUp,
                (Err(Failure::Other), Some(Progress::Retrying { retries_left, .. })) => {
                    Progress::Retrying { retries_left: retries_left - 1, next_try }
                }
                (Err(Failure::Other), _) => Progress::Retrying { retries_left: RETRIES, next_try },
            };
            if matches!(progress, Progress::GaveUp) {
                gave_up.push(node.path.clone());
            }
            self.progress.insert(node.path.clone(), progress);
        }
        let next_try = self
            .progress
            .values()
            .filter_map(|progress| match progress {
                Progress::Retrying { next_try, .. } | Progress::Locked { next_try, .. } => Some(*next_try),
                Progress::Restored | Progress::GaveUp => None,
            })
            .min();
        Step { next_try, gave_up }
    }
}
