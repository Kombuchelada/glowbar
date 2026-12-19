//! The watcher, pointed at scratch directories of ordinary files instead of /dev and the
//! real settings.

use std::fs::{self, File, Permissions};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use glowbar::lock::InstanceLock;
use glowbar::protocol::{Effect, LightingSettings};
use glowbar::restore::NodeEvent;
use glowbar::settings;
use glowbar::watch::{Event, Watcher};

fn scratch(test: &str) -> PathBuf {
    let directory = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("watch").join(test);
    let _ = fs::remove_dir_all(&directory);
    fs::create_dir_all(&directory).expect("scratch directory");
    directory
}

/// Collects events until `count` have arrived, giving up after two seconds.
fn events(watcher: &mut Watcher, count: usize) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut seen = Vec::new();
    while seen.len() < count && Instant::now() < deadline {
        seen.extend(watcher.wait(Some(Duration::from_millis(100))).expect("wait"));
    }
    seen
}

/// Everything that arrives in the next 300 ms.
fn events_now(watcher: &mut Watcher) -> Vec<Event> {
    let deadline = Instant::now() + Duration::from_millis(300);
    let mut seen = Vec::new();
    while Instant::now() < deadline {
        seen.extend(watcher.wait(Some(Duration::from_millis(50))).expect("wait"));
    }
    seen
}

#[test]
fn reports_hidraw_nodes_appearing_changing_hands_and_going() {
    let directory = scratch("lifecycle");
    let mut watcher = Watcher::new(&directory).expect("watch");
    let node = directory.join("hidraw7");

    File::create(&node).expect("create");
    fs::set_permissions(&node, Permissions::from_mode(0o660)).expect("chmod");
    fs::remove_file(&node).expect("remove");

    assert_eq!(
        events(&mut watcher, 3),
        [NodeEvent::Appeared(node.clone()), NodeEvent::PermissionsChanged(node.clone()), NodeEvent::Removed(node)].map(Event::Node)
    );
}

#[test]
fn says_nothing_about_other_devices() {
    let directory = scratch("other-devices");
    let mut watcher = Watcher::new(&directory).expect("watch");

    File::create(directory.join("ttyUSB0")).expect("create");
    File::create(directory.join("hidraw3")).expect("create");

    assert_eq!(events(&mut watcher, 1), [Event::Node(NodeEvent::Appeared(directory.join("hidraw3")))]);
}

#[test]
fn comes_back_empty_handed_when_the_time_runs_out() {
    let mut watcher = Watcher::new(&scratch("quiet")).expect("watch");
    let started = Instant::now();

    assert_eq!(watcher.wait(Some(Duration::from_millis(50))).expect("wait"), []);
    assert!(started.elapsed() >= Duration::from_millis(50));
}

#[test]
fn reports_the_settings_file_being_saved_or_edited_once_each_time() {
    let devices = scratch("settings-devices");
    let file = scratch("settings-config").join("settings.conf");
    let mut watcher = Watcher::new(&devices).expect("watch");
    watcher.watch_settings(&file).expect("watch settings");

    // What `glowbar set` and the tray do.
    settings::save(&file, &LightingSettings::new(Effect::Meteor)).expect("save");
    assert_eq!(events_now(&mut watcher), [Event::SettingsChanged]);

    // What an editor that writes in place does.
    fs::write(&file, "effect = off\n").expect("edit");
    assert_eq!(events_now(&mut watcher), [Event::SettingsChanged]);

    // Another file in the same directory is nobody's business.
    fs::write(file.with_file_name("notes.txt"), "hello").expect("write");
    assert_eq!(events_now(&mut watcher), []);
}

#[test]
fn reports_the_home_assistant_file_apart_from_the_settings_beside_it() {
    let directory = scratch("home-assistant-config");
    let settings_file = directory.join("settings.conf");
    let broker_file = directory.join("home-assistant.conf");
    let mut watcher = Watcher::new(&scratch("home-assistant-devices")).expect("watch");
    watcher.watch_settings(&settings_file).expect("watch settings");
    // The file doesn't exist yet: Home Assistant isn't set up.
    watcher.watch_home_assistant(&broker_file).expect("watch the broker file");

    fs::write(&broker_file, "host = broker\n").expect("write");
    assert_eq!(events_now(&mut watcher), [Event::HomeAssistantChanged]);

    settings::save(&settings_file, &LightingSettings::new(Effect::Meteor)).expect("save");
    assert_eq!(events_now(&mut watcher), [Event::SettingsChanged]);

    // Replaced by a rename, as an editor's save or a script's `mv` does.
    let draft = directory.join("draft");
    fs::write(&draft, "host = other\n").expect("write");
    assert_eq!(events_now(&mut watcher), []);
    fs::rename(&draft, &broker_file).expect("rename");
    assert_eq!(events_now(&mut watcher), [Event::HomeAssistantChanged]);

    // Removing the file turns Home Assistant off, so that's a change. Removing the settings
    // leaves nothing to send.
    fs::remove_file(&broker_file).expect("remove");
    assert_eq!(events_now(&mut watcher), [Event::HomeAssistantChanged]);
    fs::remove_file(&settings_file).expect("remove");
    assert_eq!(events_now(&mut watcher), []);
}

#[test]
fn reports_the_service_starting_speaking_and_ending_but_not_being_looked_up() {
    let lock_file = scratch("service-run").join("glowbar.lock");
    let mut watcher = Watcher::new(&scratch("service-devices")).expect("watch");
    watcher.watch_service(&lock_file).expect("watch the lock");
    // One change to the file may be reported more than once; what matters is that it is.
    let reported = |events: Vec<Event>| !events.is_empty() && events.iter().all(|event| *event == Event::ServiceChanged);

    let service = InstanceLock::acquire(&lock_file).expect("lock").expect("free");
    assert!(reported(events_now(&mut watcher)), "the service started");

    service.say("No permission to open /dev/hidraw3.").expect("say");
    assert!(reported(events_now(&mut watcher)), "the service has a problem to report");

    // The window looks the service up each time it hears of a change. If looking were a
    // change too, it would never stop.
    assert!(InstanceLock::holder(&lock_file).expect("look").is_some());
    assert_eq!(events_now(&mut watcher), []);

    // However the service ends, its lock file is closed.
    drop(service);
    assert!(reported(events_now(&mut watcher)), "the service ended");
}
