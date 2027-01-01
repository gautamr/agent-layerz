//! The advisory lock on a folder handle: unreachable on Windows, because no handle can exist.

use crate::sys::windows::fault::Fault;
use crate::sys::windows::handle::Handle;

/// Takes an exclusive lock on the open folder: unreachable, there is no handle.
pub(crate) fn lock_folder_exclusive(handle: &Handle) -> Result<(), Fault> {
    match *handle {}
}
