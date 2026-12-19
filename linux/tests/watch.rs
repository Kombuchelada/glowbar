//! The device-node watcher, pointed at a scratch directory of ordinary files instead of /dev.

use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use glowbar::restore::NodeEvent;
use glowbar::watch::NodeWatcher;

fn scratch(test: &str) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("watch").join(test);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("scratch directory");
    directory
}

/// Collects events until `count` have arrived, giving up after two seconds.
fn events(watcher: &mut NodeWatcher, count: usize) -> Vec<NodeEvent> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut seen = Vec::new();
    while seen.len() < count && Instant::now() < deadline {
        seen.extend(watcher.wait(Some(Duration::from_millis(100))).expect("wait"));
    }
    seen
}

#[test]
fn reports_hidraw_nodes_appearing_changing_hands_and_going() {
    let directory = scratch("lifecycle");
    let mut watcher = NodeWatcher::new(&directory).expect("watch");
    let node = directory.join("hidraw7");

    File::create(&node).expect("create");
    fs::set_permissions(&node, Permissions::from_mode(0o660)).expect("chmod");
    fs::remove_file(&node).expect("remove");

    assert_eq!(
        events(&mut watcher, 3),
        [NodeEvent::Appeared(node.clone()), NodeEvent::PermissionsChanged(node.clone()), NodeEvent::Removed(node)]
    );
}

#[test]
fn says_nothing_about_other_devices() {
    let directory = scratch("other-devices");
    let mut watcher = NodeWatcher::new(&directory).expect("watch");

    File::create(directory.join("ttyUSB0")).expect("create");
    File::create(directory.join("hidraw3")).expect("create");

    assert_eq!(events(&mut watcher, 1), [NodeEvent::Appeared(directory.join("hidraw3"))]);
}

#[test]
fn comes_back_empty_handed_when_the_time_runs_out() {
    let mut watcher = NodeWatcher::new(&scratch("quiet")).expect("watch");
    let started = Instant::now();

    assert_eq!(watcher.wait(Some(Duration::from_millis(50))).expect("wait"), []);
    assert!(started.elapsed() >= Duration::from_millis(50));
}
