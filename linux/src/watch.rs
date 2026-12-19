//! Watches a device directory for hidraw nodes coming, going and changing hands, and the
//! settings file for changes.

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
}

/// An inotify watch on a device directory, `/dev` in normal use, and optionally on the
/// settings file.
pub struct Watcher {
    inotify: OwnedFd,
    devices: PathBuf,
    /// The watch on the settings file's directory, and the file's name in it.
    settings: Option<(i32, OsString)>,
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
        let watcher = Watcher { inotify, devices: devices.to_owned(), settings: None };
        watcher.add(devices, libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB)?;
        Ok(watcher)
    }

    /// Also reports when `file` is written or replaced. Its directory has to exist.
    pub fn watch_settings(&mut self, file: &Path) -> io::Result<()> {
        let (Some(directory), Some(name)) = (file.parent(), file.file_name()) else {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "the settings file needs a directory and a name"));
        };
        // A save is a rename onto the file; an editor may write it in place instead.
        let watch = self.add(directory, libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO)?;
        self.settings = Some((watch, name.to_owned()));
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

            match &self.settings {
                Some((settings_watch, settings_name)) if watch == *settings_watch => {
                    // One save can show up as more than one event; one report is enough.
                    if name == settings_name.as_bytes() && events.last() != Some(&Event::SettingsChanged) {
                        events.push(Event::SettingsChanged);
                    }
                    continue;
                }
                _ => {}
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
