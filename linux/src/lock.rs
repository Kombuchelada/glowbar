//! Keeps two copies of the background service from running at once.

use std::fs::{File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::path::Path;

/// Held for as long as this process is the one service; the kernel lets go of it when the
/// process ends, however it ends.
pub struct InstanceLock {
    _file: File,
}

impl InstanceLock {
    /// Takes the lock on `path`, making the file if needed. `None` when another process (or
    /// another holder in this one) has it.
    pub fn acquire(path: &Path) -> io::Result<Option<InstanceLock>> {
        let file = OpenOptions::new().create(true).truncate(false).write(true).open(path)?;
        // SAFETY: flock takes a descriptor, open here for the life of `file`, and flags.
        if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
            return Ok(Some(InstanceLock { _file: file }));
        }
        let error = io::Error::last_os_error();
        if error.kind() == io::ErrorKind::WouldBlock { Ok(None) } else { Err(error) }
    }
}
