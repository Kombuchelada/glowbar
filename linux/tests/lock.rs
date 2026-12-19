//! Only one background service at a time, and a way to find the one that's running and hear
//! what it has to say.

use std::fs;
use std::path::PathBuf;

use glowbar::lock::{Holder, InstanceLock};

fn scratch(test: &str) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("lock").join(test);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("scratch directory");
    directory.join("glowbar.lock")
}

#[test]
fn a_second_holder_is_turned_away_until_the_first_lets_go() {
    let path = scratch("one-holder");

    let first = InstanceLock::acquire(&path).expect("lock").expect("nobody holds it yet");
    assert!(InstanceLock::acquire(&path).expect("lock").is_none(), "already held");

    drop(first);
    assert!(InstanceLock::acquire(&path).expect("lock").is_some(), "free again");
}

#[test]
fn the_holder_can_be_found_only_while_it_holds_the_lock() {
    let path = scratch("holder");
    // Never locked: there is no file.
    assert_eq!(InstanceLock::holder(&path).expect("look"), None);

    let lock = InstanceLock::acquire(&path).expect("lock").expect("free");
    let holder = |note: &str| Some(Holder { process_id: std::process::id(), note: note.to_owned() });
    assert_eq!(InstanceLock::holder(&path).expect("look"), holder(""));
    // What the holder says is found with it: the latest thing only, however long the last was.
    lock.say("Could not restore the lighting on /dev/hidraw3: no permission.").expect("say");
    assert_eq!(InstanceLock::holder(&path).expect("look"), holder("Could not restore the lighting on /dev/hidraw3: no permission."));
    lock.say("Fine now.").expect("say");
    assert_eq!(InstanceLock::holder(&path).expect("look"), holder("Fine now."));
    lock.say("").expect("say");
    assert_eq!(InstanceLock::holder(&path).expect("look"), holder(""));
    // Looking didn't take the lock away or keep it.
    assert!(InstanceLock::acquire(&path).expect("lock").is_none(), "still held");

    // The holder's process ID stays in the file after it's gone, and must not be believed:
    // by then it may be some other program's.
    drop(lock);
    assert_eq!(fs::read_to_string(&path).expect("read"), format!("{}\n", std::process::id()));
    assert_eq!(InstanceLock::holder(&path).expect("look"), None);
    assert!(InstanceLock::acquire(&path).expect("lock").is_some(), "and it is free to take");
}
