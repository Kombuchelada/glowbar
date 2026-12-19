//! When a controller is sent the saved settings: every time it appears, with quick retries
//! (docs/adr/0004-restore-on-every-connect.md). Time and controllers are both made up here.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use glowbar::hidraw::ControllerNode;
use glowbar::restore::{NodeEvent, Restorer};

fn node(name: &str) -> ControllerNode {
    ControllerNode { path: PathBuf::from("/dev").join(name), name: "Fake Monitor".to_owned() }
}

fn ms(milliseconds: u64) -> Duration {
    Duration::from_millis(milliseconds)
}

/// A controller that fails its first `failures` tries and records every try.
struct Tries {
    failures: u32,
    made: Vec<PathBuf>,
}

impl Tries {
    fn failing(failures: u32) -> Tries {
        Tries { failures, made: Vec::new() }
    }

    fn run(&mut self, restorer: &mut Restorer, now: Instant, present: &[ControllerNode]) -> Option<Instant> {
        restorer.run(now, present, |node| {
            self.made.push(node.path.clone());
            if self.failures == 0 {
                Ok(())
            } else {
                self.failures -= 1;
                Err(())
            }
        })
    }
}

#[test]
fn a_controller_gets_the_settings_every_time_it_appears() {
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(0));
    let present = [node("hidraw9")];

    // Already plugged in when the service starts.
    assert_eq!(tries.run(&mut restorer, start, &present), None);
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
fn a_failed_restore_is_retried_every_250_ms_up_to_4_times() {
    for (failures, expected_tries) in [(2, 3), (10, 5)] {
        let start = Instant::now();
        let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(failures));
        let present = [node("hidraw9")];

        assert_eq!(tries.run(&mut restorer, start, &present), Some(start + ms(250)));
        tries.run(&mut restorer, start + ms(249), &present);
        assert_eq!(tries.made.len(), 1, "not before 250 ms have passed");
        tries.run(&mut restorer, start + ms(250), &present);
        assert_eq!(tries.made.len(), 2);

        let mut next_try = None;
        for step in 2..40 {
            next_try = tries.run(&mut restorer, start + ms(250 * step), &present);
        }
        assert_eq!(tries.made.len(), expected_tries, "after {failures} failures");
        assert_eq!(next_try, None, "nothing left to wait for");
    }
}

#[test]
fn retries_stop_when_the_controller_goes_away() {
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(1));

    tries.run(&mut restorer, start, &[node("hidraw9")]);
    assert_eq!(tries.run(&mut restorer, start + ms(250), &[]), None);
    assert_eq!(tries.made, [PathBuf::from("/dev/hidraw9")]);

    // Its replacement starts from scratch.
    tries.run(&mut restorer, start + ms(300), &[node("hidraw10")]);
    assert_eq!(tries.made, [PathBuf::from("/dev/hidraw9"), PathBuf::from("/dev/hidraw10")]);
}

#[test]
fn a_permission_change_brings_an_immediate_new_try_unless_the_settings_already_went() {
    let start = Instant::now();
    let (mut restorer, mut tries) = (Restorer::new(), Tries::failing(5));
    let present = [node("hidraw9")];
    for step in 0..10 {
        tries.run(&mut restorer, start + ms(250 * step), &present);
    }
    assert_eq!(tries.made.len(), 5, "gave up");

    // udev hands the node to the user later than the retries lasted.
    restorer.note(&NodeEvent::PermissionsChanged(present[0].path.clone()));
    tries.run(&mut restorer, start + ms(9000), &present);
    assert_eq!(tries.made.len(), 6);

    // That try worked. Another permission change is no reason to send the settings again.
    restorer.note(&NodeEvent::PermissionsChanged(present[0].path.clone()));
    tries.run(&mut restorer, start + ms(9500), &present);
    assert_eq!(tries.made.len(), 6);
}
