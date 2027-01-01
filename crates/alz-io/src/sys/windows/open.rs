//! Opening and creating: refused on Windows until the native port (decision-46, TASK-175).
//!
//! Each primitive that would create a handle returns [`Fault`] without touching the file system.
//! There is no handle, so nothing below a refused open can happen either.

use std::ffi::OsStr;
use std::path::Path;

use crate::sys::windows::fault::Fault;
use crate::sys::windows::handle::Handle;
use crate::sys::{FilePermissions, Wait};

/// The root folder: refused.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) const fn open_root_folder() -> Result<Handle, Fault> {
    Err(Fault::unsupported())
}

/// The folder at `path`: refused.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) const fn open_folder_path(_path: &Path) -> Result<Handle, Fault> {
    Err(Fault::unsupported())
}

/// The folder at `path`, a link at its last name refused: refused.
///
/// # Errors
///
/// Always: not supported on Windows yet.
pub(crate) const fn open_folder_path_without_final_link(_path: &Path) -> Result<Handle, Fault> {
    Err(Fault::unsupported())
}

/// The folder `name` in `parent`: unreachable, there is no handle.
pub(crate) fn open_child_folder(
    parent: &Handle,
    _name: impl AsRef<OsStr>,
) -> Result<Handle, Fault> {
    match *parent {}
}

/// The file `name` in `parent`: unreachable, there is no handle.
pub(crate) fn open_child_file(
    parent: &Handle,
    _name: impl AsRef<OsStr>,
    _wait: Wait,
) -> Result<Handle, Fault> {
    match *parent {}
}

/// A new file `name` in `parent`: unreachable, there is no handle.
pub(crate) fn create_child_file(
    parent: &Handle,
    _name: impl AsRef<OsStr>,
) -> Result<Handle, Fault> {
    match *parent {}
}

/// A new file `name` in `parent` with the given permissions: unreachable, there is no handle.
pub(crate) fn create_child_file_as(
    parent: &Handle,
    _name: impl AsRef<OsStr>,
    _permissions: FilePermissions,
) -> Result<Handle, Fault> {
    match *parent {}
}
