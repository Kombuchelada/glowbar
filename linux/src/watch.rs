//! Watches a device directory for hidraw nodes coming, going and changing hands.

use std::ffi::CString;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::restore::NodeEvent;

/// An inotify watch on one directory, `/dev` in normal use.
pub struct NodeWatcher {
    inotify: OwnedFd,
    directory: PathBuf,
}

impl NodeWatcher {
    /// Starts watching. Events from this moment on are kept until [`NodeWatcher::wait`]
    /// collects them, so look for controllers that are already there after calling this.
    pub fn new(directory: &Path) -> io::Result<NodeWatcher> {
        // SAFETY: inotify_init1 takes no pointers; a non-negative result is a new descriptor
        // that nothing else owns.
        let inotify = unsafe {
            let fd = libc::inotify_init1(libc::IN_CLOEXEC);
            if fd < 0 {
                return Err(io::Error::last_os_error());
            }
            OwnedFd::from_raw_fd(fd)
        };
        let path = CString::new(directory.as_os_str().as_bytes())?;
        // SAFETY: `path` is a NUL-terminated string that outlives the call.
        let watch =
            unsafe { libc::inotify_add_watch(inotify.as_raw_fd(), path.as_ptr(), libc::IN_CREATE | libc::IN_DELETE | libc::IN_ATTRIB) };
        if watch < 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(NodeWatcher { inotify, directory: directory.to_owned() })
    }

    /// Waits for something to happen to a hidraw node, for `timeout` at most or for as long
    /// as it takes. Returns what happened, in order; empty when the time ran out.
    pub fn wait(&mut self, timeout: Option<Duration>) -> io::Result<Vec<NodeEvent>> {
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

    /// Picks the hidraw events out of what inotify wrote: a run of `struct inotify_event`,
    /// each a 16-byte header (watch, mask, cookie, name length) and then the padded name.
    fn events(&self, mut bytes: &[u8]) -> Vec<NodeEvent> {
        const HEADER: usize = 16;
        let mut events = Vec::new();
        while bytes.len() >= HEADER {
            let mask = u32::from_ne_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
            let name_length = u32::from_ne_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]) as usize;
            let Some(name) = bytes.get(HEADER..HEADER + name_length) else { break };
            bytes = &bytes[HEADER + name_length..];
            let name = name.split(|&byte| byte == 0).next().unwrap_or_default();
            let Ok(name) = std::str::from_utf8(name) else { continue };
            if !name.starts_with("hidraw") {
                continue;
            }
            let path = self.directory.join(name);
            if mask & libc::IN_CREATE != 0 {
                events.push(NodeEvent::Appeared(path));
            } else if mask & libc::IN_DELETE != 0 {
                events.push(NodeEvent::Removed(path));
            } else if mask & libc::IN_ATTRIB != 0 {
                events.push(NodeEvent::PermissionsChanged(path));
            }
        }
        events
    }
}
