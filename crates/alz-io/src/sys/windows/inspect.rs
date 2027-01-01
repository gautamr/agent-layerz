//! Looking at an entry: refused or unreachable on Windows until the native port (decision-46).

use std::ffi::OsStr;
use std::path::Path;

use crate::sys::windows::fault::Fault;
use crate::sys::windows::handle::Handle;
use crate::sys::{FileFacts, Status};

/// What the open handle is: unreachable, there is no handle.
pub(crate) fn status_of(handle: &Handle) -> Result<Status, Fault> {
    match *handle {}
}

/// What the name is in `parent`: unreachable, there is no handle.
pub(crate) fn child_status(parent: &Handle, _name: impl AsRef<OsStr>) -> Result<Status, Fault> {
    match *parent {}
}

/// What is at `path`: refused, so a caller that needs the owner treats the entry as one that
/// cannot be checked.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) const fn path_status(_path: &Path) -> Result<Status, Fault> {
    Err(Fault::unsupported())
}

/// Whether the folder behind `handle` is the folder at `path`: unreachable, there is no handle.
pub(crate) fn same_folder(handle: &Handle, _path: &Path) -> Result<bool, Fault> {
    match *handle {}
}

/// Where the link `name` in `parent` points: unreachable, there is no handle.
pub(crate) fn read_child_link(parent: &Handle, _name: impl AsRef<OsStr>) -> Result<Vec<u8>, Fault> {
    match *parent {}
}

/// Whether `candidate` is a program that may be run: never, on Windows, until a program can be
/// run there (git and `claude` are not found, so nothing is started).
pub(crate) const fn is_executable_file(_candidate: &Path) -> bool {
    false
}

/// What one `fstat` of the open handle says: unreachable, there is no handle.
pub(crate) fn file_facts(handle: &Handle) -> Result<FileFacts, Fault> {
    match *handle {}
}
