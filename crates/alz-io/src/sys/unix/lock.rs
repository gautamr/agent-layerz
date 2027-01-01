//! The advisory lock on a folder handle.

use rustix::fs::{self, FlockOperation};

use crate::sys::unix::fault::Fault;
use crate::sys::unix::handle::Handle;

/// Takes an exclusive advisory lock on the open folder (`flock`), without waiting. The lock lives
/// as long as the open file description, so it ends when the last duplicate of the handle is
/// closed or the process ends.
///
/// # Errors
///
/// The failure of the system; [`Fault::is_busy`] when another process holds the lock.
pub(crate) fn lock_folder_exclusive(handle: &Handle) -> Result<(), Fault> {
    fs::flock(handle, FlockOperation::NonBlockingLockExclusive).map_err(Fault::from)
}
