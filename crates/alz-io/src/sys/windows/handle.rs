//! An open file or folder: none can exist on Windows yet.

use std::fs::File;
use std::io;

/// An open file or folder. It has no value on Windows yet, because every primitive that would
/// open one refuses (decision-46, TASK-175). Everything that takes a handle is therefore out of
/// reach there, and the compiler knows it.
#[derive(Debug)]
pub(crate) enum Handle {}

/// A second handle on the same file or folder.
pub(crate) fn duplicate(handle: &Handle) -> io::Result<Handle> {
    match *handle {}
}

/// The handle as a file, to read or write it.
#[expect(
    clippy::needless_pass_by_value,
    reason = "the signature is the platform seam's; the handle has no value here"
)]
pub(crate) fn into_file(handle: Handle) -> File {
    match handle {}
}
