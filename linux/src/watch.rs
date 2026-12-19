//! Watches a device directory for hidraw nodes coming, going and changing hands, and the
//! settings file, the Home Assistant connection's file and the service's lock for changes.

use std::ffi::{CString, OsString};
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::restore::NodeEvent;

/// Something the watcher saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    Node(NodeEvent),
    /// The settings file was written or replaced.
    SettingsChanged,
    /// The file that says how to reach Home Assistant was written, replaced or removed.
    HomeAssistantChanged,
    /// The service's lock file was written or closed: the service started, stopped, or has
    /// something new to say.
    ServiceChanged,
}

/// An inotify watch on a device directory, `/dev` in normal use, and optionally on the
/// settings file and the Home Assistant connection's file.
pub struct Watcher {
    inotify: OwnedFd,
    devices: PathBuf,
    /// For each file watched: the watch on its directory, its name there, and what a change
    /// to it is reported as.
    files: Vec<(i32, OsString, Event)>,
}

impl Watcher {
    /// Starts watching `devices`. Events from this moment on are kept until [`Watcher::wait`]
    /// collects them, so look for controllers that are already there after calling this.
    pub fn new(devices: &Path) -> io::Result<Watcher> {
        // SAFETY: inotify_init1 takes no pointers; a non-negative result is a new descriptor
        // that nothing else owns.
        let inotify = unsafe {
            let fd = libc::inotify_init1(libc::IN_CLOEXEC);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(fd)
        };
        let watcher = Watcher { inotify, devices: devices.to_owned(), files: Vec::new() };
        watcher.add(devices, libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB)?;
        Ok(watcher)
    }

    /// Also reports when `file` is written or replaced. Its directory has to exist.
    pub fn watch_settings(&mut self, file: &Path) -> io::Result<()> {
        self.watch_file(file, Event::SettingsChanged)
    }

    /// Also reports when `file` is written, replaced or removed. Its directory has to exist;
    /// the file doesn't.
    pub fn watch_home_assistant(&mut self, file: &Path) -> io::Result<()> {
        self.watch_file(file, Event::HomeAssistantChanged)
    }

    /// Also reports when the service's lock `file` is written in place, which its holder
    /// does on taking it and to say something, and when it is closed, which happens when
    /// the holder ends. Its directory has to exist; the file doesn't.
    pub fn watch_service(&mut self, file: &Path) -> io::Result<()> {
        self.watch_file(file, Event::ServiceChanged)
    }

    fn watch_file(&mut self, file: &Path, event: Event) -> io::Result<()> {
        let (Some(directory), Some(name)) = (file.parent(), file.file_name()) else {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "a file to watch needs a directory and a name"));
        };
        let changes = if event == Event::ServiceChanged {
            libc::IN_MODIFY | libc::IN_CLOSE_WRITE
        } else {
            // A save is a rename onto the file; an editor may write it in place instead.
            // Files in one directory share one watch, so they share this mask too.
            libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_DELETE
        };
        let watch = self.add(directory, changes)?;
        self.files.push((watch, name.to_owned(), event));
        Ok(())
    }

    fn add(&self, directory: &Path, mask: u32) -> io::Result<i32> {
        let path = CString::new(directory.as_os_str().as_bytes())?;
        // SAFETY: `path` is a NUL-terminated string that outlives the call.
        let watch = unsafe { libc::inotify_add_watch(self.inotify.as_raw_fd(), path.as_ptr(), mask) };
        if watch < 0 { Err(io::Error::last_os_error()) } else { Ok(watch) }
    }

    /// Waits for something to happen, for `timeout` at most or for as long as it takes.
    /// Returns what happened, in order; empty when the time ran out.
    pub fn wait(&mut self, timeout: Option<Duration>) -> io::Result<Vec<Event>> {
        let milliseconds = match timeout {
            // Rounded up, so a caller with a deadline doesn't wake just before it.
            Some(timeout) => i32::try_from(timeout.as_micros().div_ceil(1000)).unwrap_or(i32::MAX),
            None => -1,
        };
        let mut poll = libc::pollfd { fd: self.inotify.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: `poll` points at one pollfd, the count passed.
        let ready = unsafe { libc::poll(&mut poll, 1, milliseconds) };
        if ready < 0 {
            let error = io::Error::last_os_error();
            return if error.kind() == io::ErrorKind::Interrupted { Ok(Vec::new()) } else { Err(error) };
        }
        if ready == 0 {
            return Ok(Vec::new());
        }
        let mut buffer = [0u8; 4096];
        // SAFETY: the kernel writes at most `buffer.len()` bytes into `buffer`.
        let length = unsafe { libc::read(self.inotify.as_raw_fd(), buffer.as_mut_ptr().cast(), buffer.len()) };
        if length < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(self.events(&buffer[..length as usize]))
    }

    /// Picks the events that matter out of what inotify wrote: a run of `struct
    /// inotify_event`, each a 16-byte header (watch, mask, cookie, name length) and then the
    /// padded name.
    fn events(&self, mut bytes: &[u8]) -> Vec<Event> {
        const HEADER: usize = 16;
        let mut events = Vec::new();
        while bytes.len() >= HEADER {
            let watch = i32::from_ne_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
            let mask = u32::from_ne_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
            let name_length = u32::from_ne_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            let Some(name) = bytes.get(HEADER..HEADER + name_length) else { break };
            bytes = &bytes[HEADER + name_length..];
            let name = name.split(|&byte| byte == 0).next().unwrap_or_default();

            if self.files.iter().any(|(file_watch, _, _)| watch == *file_watch) {
                let changed = self.files.iter().find(|(file_watch, file, _)| watch == *file_watch && name == file.as_bytes());
                if let Some((_, _, event)) = changed {
                    // The settings file going away isn't a change to send; and one save can
                    // show up as more than one event, where one report is enough.
                    let removed = mask & (libc::IN_DELETE | libc::IN_MOVED_FROM) != 0;
                    if !(removed && *event == Event::SettingsChanged) && events.last() != Some(event) {
                        events.push(event.clone());
                    }
                }
                continue;
            }
            let Ok(name) = std::str::from_utf8(name) else { continue };
            if !name.starts_with("hidraw") {
                continue;
            }
            let path = self.devices.join(name);
            if mask & libc::IN_CREATE != 0 {
                events.push(Event::Node(NodeEvent::Appeared(path)));
            } else if mask & libc::IN_DELETE != 0 {
                events.push(Event::Node(NodeEvent::Removed(path)));
            } else if mask & libc::IN_ATTRIB != 0 {
                events.push(Event::Node(NodeEvent::PermissionsChanged(path)));
            }
        }
        events
    }
}
