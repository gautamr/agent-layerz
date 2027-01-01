//! Looking at an entry, without following a link unless the primitive says so.

use std::ffi::OsStr;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use rustix::fs::{self, AtFlags, FileType, Mode, Stat};

use crate::sys::unix::fault::Fault;
use crate::sys::unix::handle::Handle;
use crate::sys::{EntryKind, FileFacts, FileId, Status};

/// The kind of entry a file type is.
pub(super) const fn entry_kind(file_type: FileType) -> Option<EntryKind> {
    match file_type {
        FileType::Directory => Some(EntryKind::Folder),
        FileType::RegularFile => Some(EntryKind::RegularFile),
        FileType::Symlink => Some(EntryKind::Link),
        FileType::Fifo | FileType::Socket | FileType::CharacterDevice | FileType::BlockDevice => {
            Some(EntryKind::Other)
        }
        FileType::Unknown => None,
    }
}

fn status_from(stat: &Stat) -> Status {
    let mode = Mode::from_raw_mode(stat.st_mode);
    Status::new(
        entry_kind(FileType::from_raw_mode(stat.st_mode)).unwrap_or(EntryKind::Other),
        stat.st_uid,
        mode.intersects(Mode::WGRP | Mode::WOTH),
        mode.contains(Mode::XUSR),
        FileId::new(i128::from(stat.st_dev), i128::from(stat.st_ino)),
    )
}

/// What the open handle is: `fstat` on that handle, never on a name.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn status_of(handle: &Handle) -> Result<Status, Fault> {
    fs::fstat(handle)
        .map(|stat| status_from(&stat))
        .map_err(Fault::from)
}

/// What one `fstat` of the open handle says about the file: the facts a rewrite decides on.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn file_facts(handle: &Handle) -> Result<FileFacts, Fault> {
    fs::fstat(handle)
        .map(|stat| {
            FileFacts::new(
                entry_kind(FileType::from_raw_mode(stat.st_mode)).unwrap_or(EntryKind::Other),
                // `st_nlink` is `u16` on macOS and `u64` on Linux: widen to `i128`, which both fit.
                u64::try_from(i128::from(stat.st_nlink)).unwrap_or(u64::MAX),
                stat.st_uid,
                stat.st_gid,
                super::change::mode_bits(Mode::from_raw_mode(stat.st_mode)),
                FileId::new(i128::from(stat.st_dev), i128::from(stat.st_ino)),
            )
        })
        .map_err(Fault::from)
}

/// What the name is in `parent`, looked at without following a link (`lstat` relative to the
/// handle).
///
/// # Errors
///
/// The failure of the system, `ENOENT` when there is no such name.
pub(crate) fn child_status(parent: &Handle, name: impl AsRef<OsStr>) -> Result<Status, Fault> {
    fs::statat(parent, name.as_ref(), AtFlags::SYMLINK_NOFOLLOW)
        .map(|stat| status_from(&stat))
        .map_err(Fault::from)
}

/// What is at `path`, looked at without following a link at its last name (`lstat`).
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn path_status(path: &Path) -> Result<Status, Fault> {
    fs::lstat(path)
        .map(|stat| status_from(&stat))
        .map_err(Fault::from)
}

/// Whether the folder behind `handle` is the folder at `path`, which is followed to its end.
///
/// # Errors
///
/// The failure of looking at either.
pub(crate) fn same_folder(handle: &Handle, path: &Path) -> Result<bool, Fault> {
    let mine = fs::fstat(handle)?;
    let theirs = fs::stat(path)?;
    Ok(mine.st_dev == theirs.st_dev && mine.st_ino == theirs.st_ino)
}

/// Where the link `name` in `parent` points, as the bytes the system holds.
///
/// # Errors
///
/// The failure of the system.
pub(crate) fn read_child_link(parent: &Handle, name: impl AsRef<OsStr>) -> Result<Vec<u8>, Fault> {
    fs::readlinkat(parent, name.as_ref(), Vec::new())
        .map(std::ffi::CString::into_bytes)
        .map_err(Fault::from)
}

/// Whether `candidate` is a regular file, after links, that has an execute bit.
pub(crate) fn is_executable_file(candidate: &Path) -> bool {
    std::fs::metadata(candidate)
        .is_ok_and(|metadata| metadata.is_file() && metadata.permissions().mode() & 0o111 != 0)
}
