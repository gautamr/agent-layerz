//! An open file or folder.

use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;

/// An open file or folder. On Unix, the file descriptor.
pub(crate) type Handle = OwnedFd;

/// A second handle on the same file or folder.
pub(crate) fn duplicate(handle: &Handle) -> io::Result<Handle> {
    handle.try_clone()
}

/// The handle as a file, to read or write it.
pub(crate) fn into_file(handle: Handle) -> File {
    File::from(handle)
}
