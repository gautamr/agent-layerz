//! Changing the file system: unreachable on Windows, because no handle can exist.

use std::ffi::OsStr;

use crate::sys::windows::fault::Fault;
use crate::sys::windows::handle::Handle;
use crate::sys::{FilePermissions, FolderPermissions};

/// Makes the folder `name` in `parent`.
pub(crate) fn create_child_folder(
    parent: &Handle,
    _name: impl AsRef<OsStr>,
    _permissions: FolderPermissions,
) -> Result<(), Fault> {
    match *parent {}
}

/// Makes the folder `name` in `parent` unless it exists.
pub(crate) fn ensure_child_folder(
    parent: &Handle,
    _name: impl AsRef<OsStr>,
    _permissions: FolderPermissions,
) -> Result<(), Fault> {
    match *parent {}
}

/// Sets the permissions of an open file.
pub(crate) fn set_file_permissions(
    handle: &Handle,
    _permissions: FilePermissions,
) -> Result<(), Fault> {
    match *handle {}
}

/// Removes the file or link `name` in `parent`.
pub(crate) fn unlink_child(parent: &Handle, _name: impl AsRef<OsStr>) -> Result<(), Fault> {
    match *parent {}
}

/// Removes the empty folder `name` in `parent`.
pub(crate) fn remove_child_folder(parent: &Handle, _name: impl AsRef<OsStr>) -> Result<(), Fault> {
    match *parent {}
}

/// Renames `from` to `to` in `folder`, replacing what is at `to`.
pub(crate) fn rename_child(
    folder: &Handle,
    _from: impl AsRef<OsStr>,
    _to: impl AsRef<OsStr>,
) -> Result<(), Fault> {
    match *folder {}
}

/// Renames `from` to `to` in `folder`, replacing nothing.
pub(crate) fn rename_child_without_replacing(
    folder: &Handle,
    _from: impl AsRef<OsStr>,
    _to: impl AsRef<OsStr>,
) -> Result<(), Fault> {
    match *folder {}
}

/// Gives the file `from` in `from_folder` a second name `to` in `to_folder`.
pub(crate) fn link_child(
    from_folder: &Handle,
    _from: impl AsRef<OsStr>,
    _to_folder: &Handle,
    _to: impl AsRef<OsStr>,
) -> Result<(), Fault> {
    match *from_folder {}
}

/// Removes the folder `name` in `parent` and everything in it.
pub(crate) fn remove_tree(parent: &Handle, _name: impl AsRef<OsStr>) -> Result<(), Fault> {
    match *parent {}
}

/// Moves the folder `from` in `from_parent` to `to` in `to_parent`, replacing nothing.
pub(crate) fn move_child_folder_without_replacing(
    from_parent: &Handle,
    _from: impl AsRef<OsStr>,
    _to_parent: &Handle,
    _to: impl AsRef<OsStr>,
) -> Result<(), Fault> {
    match *from_parent {}
}

/// Gives the open file a group.
pub(crate) fn set_file_group(handle: &Handle, _group: u32) -> Result<(), Fault> {
    match *handle {}
}
