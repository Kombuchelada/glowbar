//! Keeps two copies of the background service from running at once, and two copies of the
//! window, and lets one process find the other: the lock file holds its holder's process ID,
//! and under it whatever the holder last had to say.

use std::fs::{self, File, OpenOptions};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::FileExt;
use std::path::Path;

/// Held for as long as this process is the one service (or the one window); the kernel lets
/// go of it when the process ends, however it ends.
pub struct InstanceLock {
    file: File,
}

/// The process holding a lock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub process_id: u32,
    /// What it last passed to [`InstanceLock::say`]; empty when nothing.
    pub note: String,
}

fn try_lock(file: &File, kind: libc::c_int) -> io::Result<bool> {
    // SAFETY: flock takes a descriptor, open here for the life of `file`, and flags.
    if unsafe { libc::flock(file.as_raw_fd(), kind | libc::LOCK_NB) } == 0 {
        return Ok(true);
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::WouldBlock { Ok(false) } else { Err(error) }
}

impl InstanceLock {
    /// Takes the lock on `path`, making the file if needed, and writes this process's ID in
    /// it. `None` when another process (or another holder in this one) has it.
    pub fn acquire(path: &Path) -> io::Result<Option<InstanceLock>> {
        let file = OpenOptions::new().create(true).truncate(false).write(true).open(path)?;
        if !try_lock(&file, libc::LOCK_EX)? {
            return Ok(None);
        }
        let lock = InstanceLock { file };
        lock.say("")?;
        Ok(Some(lock))
    }

    /// Leaves `note` in the lock file for whoever looks the holder up, in place of the last
    /// one. A watch on the file sees it change.
    pub fn say(&self, note: &str) -> io::Result<()> {
        // The process ID is rewritten along with it, in one write, so the file always starts
        // with it.
        let text = format!("{}\n{note}", std::process::id());
        self.file.write_all_at(text.as_bytes(), 0)?;
        self.file.set_len(text.len() as u64)
    }

    /// The process that holds the lock on `path` right now, or `None` when nobody does. A
    /// process ID left in the file by a holder that is gone is not reported.
    pub fn holder(path: &Path) -> io::Result<Option<Holder>> {
        let file = match File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error),
        };
        // A shared lock is refused exactly while a holder has its exclusive one. Closing
        // `file` gives it back at once.
        if try_lock(&file, libc::LOCK_SH)? {
            return Ok(None);
        }
        let text = fs::read_to_string(path)?;
        let (process_id, note) = text.split_once('\n').unwrap_or((&text, ""));
        Ok(process_id.trim().parse().ok().map(|process_id| Holder { process_id, note: note.trim().to_owned() }))
    }
}
