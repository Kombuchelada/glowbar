//! When a controller is sent the saved settings: every time it appears, with quick retries
//! (docs/adr/0004-restore-on-every-connect.md), and with a longer wait for a node that udev
//! hasn't handed over yet. Time and controllers are both made up here.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use glowbar::hidraw::ControllerNode;
use glowbar::restore::{Failure, NodeEvent, Restorer, Step};

fn node(name: &str) -> ControllerNode {
    ControllerNode { path: PathBuf::from("/dev").join(name), name: "Fake Monitor".to_owned() }
}

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

/// A controller that fails its first `failures` tries in one way and records every try.
struct Tries {
    failures: u32,
    failure: Failure,
    made: Vec<PathBuf>,
}

impl Tries {
    fn failing(failures: u32, failure: Failure) -> Tries {
        Tries { failures, failure, made: Vec::new() }
    }

    fn working() -> Tries {
        Tries::failing(0, Failure::Other)
    }

    fn run(&mut self, restorer: &mut Restorer, now: Instant, present: &[ControllerNode]) -> Step {
        restorer.run(now, present, |node| {
            self.made.push(node.path.clone());
            if self.failures == 0 {
                Ok(())
            } else {
                self.failures -= 1;
                Err(self.failure)
            }
        })
    }

    /// Runs every 50 ms from `start` for `duration`, and returns every path given up on.
    fn run_for(&mut self, restorer: &mut Restorer, start: Instant, duration: Duration, present: &[ControllerNode]) -> Vec<PathBuf> {
        let mut gave_up = Vec::new();
        for tick in 0..=duration.as_millis() as u64 / 50 {
            gave_up.extend(self.run(restorer, start + ms(50 * tick), present).gave_up);
        }
        gave_up
    }
}

#[test]
fn a_controller_gets_the_settings_every_time_it_appears() {
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::working());
    let present = [node("hidraw9")];

    // Already plugged in when the service starts.
    assert_eq!(tries.run(&mut restorer, start, &present), Step::default());
    assert_eq!(tries.made.len(), 1);

    // Still there, nothing new: it isn't sent the settings again.
    tries.run(&mut restorer, start + ms(5000), &present);
    assert_eq!(tries.made.len(), 1);

    // The monitor cut its power and the controller came back under the same name before the
    // service looked again.
    restorer.note(&NodeEvent::Removed(present[0].path.clone()));
    restorer.note(&NodeEvent::Appeared(present[0].path.clone()));
    tries.run(&mut restorer, start + ms(30_000), &present);
    assert_eq!(tries.made.len(), 2);
}

#[test]
fn changed_settings_go_to_every_connected_controller() {
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::working());
    let present = [node("hidraw4"), node("hidraw9")];
    tries.run(&mut restorer, start, &present);
    assert_eq!(tries.made.len(), 2);

    restorer.settings_changed();
    tries.run(&mut restorer, start + ms(100), &present);
    assert_eq!(tries.made.len(), 4, "both sent the new settings");

    tries.run(&mut restorer, start + ms(200), &present);
    assert_eq!(tries.made.len(), 4, "and only once");
}

#[test]
fn a_failed_restore_is_retried_every_250_ms_up_to_4_times() {
    for (failures, expected_tries) in [(2, 3), (10, 5)] {
        let start = Instant::now();
        let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(failures, Failure::Other));
        let present = [node("hidraw9")];

        assert_eq!(tries.run(&mut restorer, start, &present).next_try, Some(start + ms(250)));
        tries.run(&mut restorer, start + ms(249), &present);
        assert_eq!(tries.made.len(), 1, "not before 250 ms have passed");
        tries.run(&mut restorer, start + ms(250), &present);
        assert_eq!(tries.made.len(), 2);

        let gave_up = tries.run_for(&mut restorer, start + ms(300), ms(10_000), &present);
        assert_eq!(tries.made.len(), expected_tries, "after {failures} failures");
        let expected_gave_up = if failures >= expected_tries as u32 { vec![present[0].path.clone()] } else { vec![] };
        assert_eq!(gave_up, expected_gave_up, "after {failures} failures");
        assert_eq!(tries.run(&mut restorer, start + ms(20_000), &present), Step::default(), "nothing left to wait for");
    }
}

#[test]
fn retries_stop_when_the_controller_goes_away() {
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(1, Failure::Other));

    tries.run(&mut restorer, start, &[node("hidraw9")]);
    assert_eq!(tries.run(&mut restorer, start + ms(250), &[]), Step::default());
    assert_eq!(tries.made, [PathBuf::from("/dev/hidraw9")]);

    // Its replacement starts from scratch.
    tries.run(&mut restorer, start + ms(300), &[node("hidraw10")]);
    assert_eq!(tries.made, [PathBuf::from("/dev/hidraw9"), PathBuf::from("/dev/hidraw10")]);
}

#[test]
fn a_node_udev_has_not_handed_over_yet_is_tried_until_it_opens() {
    // As seen on a real machine: the node opened 2.5 s after it appeared, long after the 4
    // retries a controller that doesn't answer would get.
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(10, Failure::NoPermission));
    let present = [node("hidraw4")];

    let gave_up = tries.run_for(&mut restorer, start, ms(5000), &present);

    assert_eq!(tries.made.len(), 11, "one try every 250 ms until the one that worked, at 2.5 s");
    assert_eq!(gave_up, Vec::<PathBuf>::new());
}

#[test]
fn a_node_that_never_opens_is_given_up_on_after_10_seconds() {
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(u32::MAX, Failure::NoPermission));
    let present = [node("hidraw4")];

    let gave_up = tries.run_for(&mut restorer, start, ms(9950), &present);
    assert_eq!((tries.made.len(), gave_up.len()), (40, 0), "still trying just before 10 s");

    let gave_up = tries.run_for(&mut restorer, start + ms(10_000), ms(20_000), &present);
    assert_eq!(gave_up, [present[0].path.clone()], "reported once");
    assert_eq!(tries.made.len(), 41, "and not tried again");
}

#[test]
fn a_permission_change_brings_an_immediate_new_try_unless_the_settings_already_went() {
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(2, Failure::NoPermission));
    let present = [node("hidraw9")];
    let changed = NodeEvent::PermissionsChanged(present[0].path.clone());

    tries.run(&mut restorer, start, &present);
    // udev hands the node over 10 ms later; the next timed try would be at 250 ms.
    restorer.note(&changed);
    tries.run(&mut restorer, start + ms(10), &present);
    assert_eq!(tries.made.len(), 2, "tried at once");

    // The same after giving up: a late handover is still acted on.
    let mut stuck = Tries::failing(u32::MAX, Failure::NoPermission);
    let mut late = Restorer::new();
    stuck.run_for(&mut late, start, ms(15_000), &present);
    let before = stuck.made.len();
    late.note(&changed);
    stuck.run(&mut late, start + ms(60_000), &present);
    assert_eq!(stuck.made.len(), before + 1);

    // Once the settings went, another permission change is no reason to send them again.
    tries.run(&mut restorer, start + ms(300), &present);
    assert_eq!(tries.made.len(), 3, "the third try worked");
    restorer.note(&changed);
    tries.run(&mut restorer, start + ms(9500), &present);
    assert_eq!(tries.made.len(), 3);
}
