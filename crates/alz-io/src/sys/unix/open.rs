//! Opening and creating, relative to a folder handle and never through a link (decision-27).

use std::ffi::OsStr;
use std::path::Path;

use rustix::fs::{self, Mode, OFlags};

use crate::sys::unix::fault::Fault;
use crate::sys::unix::handle::Handle;
use crate::sys::{FilePermissions, Wait};

/// A folder, never through a link at its last name.
const FOLDER: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// The root folder `/`.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn open_root_folder() -> Result<Handle, Fault> {
    fs::open("/", FOLDER, Mode::empty()).map_err(Fault::from)
}

/// The folder at `path`. A link in `path`, its last name included, is followed, because a person
/// typed the path.
///
/// # Errors
///
/// The failure of the system, `ENOENT` or `ENOTDIR` when there is no folder.
pub(crate) fn open_folder_path(path: &Path) -> Result<Handle, Fault> {
    fs::open(
        path,
        OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
        Mode::empty(),
    )
    .map_err(Fault::from)
}

/// The folder at `path`, which the caller derived itself: a link at its last name is refused (the
/// names above it are resolved by the system).
///
/// # Errors
///
/// The failure of the system, `ELOOP` or `ENOTDIR` when the last name is not a folder.
pub(crate) fn open_folder_path_without_final_link(path: &Path) -> Result<Handle, Fault> {
    fs::open(path, FOLDER, Mode::empty()).map_err(Fault::from)
}

/// The folder `name` in `parent`, never through a link. The open cannot wait on a pipe or a
/// device that was swapped in for the folder (`O_NONBLOCK`; a folder is unaffected by it).
///
/// # Errors
///
/// The failure of the system: `ENOENT`, and `ELOOP` or `ENOTDIR` for a link or a name that is not
/// a folder.
pub(crate) fn open_child_folder(parent: &Handle, name: impl AsRef<OsStr>) -> Result<Handle, Fault> {
    fs::openat(
        parent,
        name.as_ref(),
        FOLDER | OFlags::NONBLOCK,
        Mode::empty(),
    )
    .map_err(Fault::from)
}

/// The file `name` in `parent`, for reading, never through a link. With [`Wait::Never`] a pipe
/// swapped in for the file cannot block the open and a terminal device never becomes the
/// process's controlling terminal.
///
/// # Errors
///
/// The failure of the system: `ENOENT`, `ELOOP` for a link, `ENXIO` for a socket.
pub(crate) fn open_child_file(
    parent: &Handle,
    name: impl AsRef<OsStr>,
    wait: Wait,
) -> Result<Handle, Fault> {
    let flags = match wait {
        Wait::Never => OFlags::NONBLOCK | OFlags::NOCTTY,
        Wait::Allowed => OFlags::empty(),
    };
    fs::openat(
        parent,
        name.as_ref(),
        OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | flags,
        Mode::empty(),
    )
    .map_err(Fault::from)
}

/// A new file `name` in `parent`, for writing: it must not exist (`O_EXCL`), is never reached
/// through a link and is private to the owner (`0600`) until [`set_file_permissions`] says
/// otherwise.
///
/// [`set_file_permissions`]: crate::sys::set_file_permissions
///
/// # Errors
///
/// The failure of the system: `EEXIST` when anything is at the name.
pub(crate) fn create_child_file(parent: &Handle, name: impl AsRef<OsStr>) -> Result<Handle, Fault> {
    create_child_file_as(parent, name, FilePermissions::OwnerOnly)
}

/// [`create_child_file`] where a [`FilePermissions::Umasked`] file is created with its bits, which
/// the system narrows by the umask, and any other permissions start as `0600`.
///
/// # Errors
///
/// The failure of the system: `EEXIST` when anything is at the name.
pub(crate) fn create_child_file_as(
    parent: &Handle,
    name: impl AsRef<OsStr>,
    permissions: FilePermissions,
) -> Result<Handle, Fault> {
    let mode = match permissions {
        FilePermissions::Umasked(bits) => crate::sys::unix::change::bits_mode(bits),
        FilePermissions::OwnerOnly
        | FilePermissions::Shared
        | FilePermissions::SharedExecutable
        | FilePermissions::Kept(_) => Mode::RUSR | Mode::WUSR,
    };
    fs::openat(
        parent,
        name.as_ref(),
        OFlags::WRONLY | OFlags::CREATE | OFlags::EXCL | OFlags::NOFOLLOW | OFlags::CLOEXEC,
        mode,
    )
    .map_err(Fault::from)
}
