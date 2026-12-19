//! Only one background service at a time.

use std::fs;
use std::path::PathBuf;

use glowbar::lock::InstanceLock;

#[test]
fn a_second_holder_is_turned_away_until_the_first_lets_go() {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lock");
    fs::create_dir_all(&directory).expect("scratch directory");
    let path = directory.join("glowbar.lock");

    let first = InstanceLock::acquire(&path).expect("lock").expect("nobody holds it yet");
    assert!(InstanceLock::acquire(&path).expect("lock").is_none(), "already held");

    drop(first);
    assert!(InstanceLock::acquire(&path).expect("lock").is_some(), "free again");
}
