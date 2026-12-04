//! Looking at one path below the repository root, one component at a time, never through a link
//! (decision-27).

use std::ffi::OsStr;
use std::io;

use alz_core::path::SafeRelPath;
use alz_core::render::write_plan::{MAX_COMPARED_BYTES, Observed};

use crate::fs::read_below::{read_at_most, require_regular};
use crate::fs::read_error::ReadError;
use crate::fs::repo_root::error::RepoError;
use crate::sys::{
    EntryKind, FaultKind, Handle, Wait, child_status, duplicate, into_file, open_child_file,
    open_child_folder,
};

/// What a step down one folder found.
pub(super) enum Below {
    /// The folder, opened.
    Folder(Handle),
    /// Not a folder to go into: the path is absent, or a link or something else on the way.
    Stop(Observed),
}

/// Opens the folder `name` in `directory` without following a link. A name that is absent, a link
/// or not a folder stops the walk with what it is.
pub(super) fn step_into<N: AsRef<OsStr> + Copy>(directory: &Handle, name: N) -> io::Result<Below> {
    match open_child_folder(directory, name) {
        Ok(handle) => Ok(Below::Folder(handle)),
        Err(fault) => match fault.kind() {
            FaultKind::Missing => Ok(Below::Stop(Observed::Absent)),
            FaultKind::Link | FaultKind::NotAFolder => classify(directory, name).map(Below::Stop),
            FaultKind::Exists
            | FaultKind::NotEmpty
            | FaultKind::IsAFolder
            | FaultKind::NoSuchDevice
            | FaultKind::Unsupported
            | FaultKind::Other => Err(fault.into()),
        },
    }
}

/// What the entry `name` is, looked at with `lstat` after the open of it was refused.
fn classify<N: AsRef<OsStr>>(directory: &Handle, name: N) -> io::Result<Observed> {
    match child_status(directory, name) {
        Ok(status) => Ok(match status.kind() {
            EntryKind::Link => Observed::Link,
            EntryKind::RegularFile | EntryKind::Folder | EntryKind::Other => Observed::NotRegular,
        }),
        Err(fault) if fault.kind() == FaultKind::Missing => Ok(Observed::Absent),
        Err(fault) => Err(fault.into()),
    }
}

/// Opens the folder at `segments` below `root`, or says what stopped the walk.
pub(super) fn folder_at<'a>(
    root: &Handle,
    segments: impl IntoIterator<Item = &'a str>,
) -> io::Result<Below> {
    segments.into_iter().try_fold(
        Below::Folder(duplicate(root)?),
        |below, segment| match below {
            Below::Folder(directory) => step_into(&directory, segment),
            stopped @ Below::Stop(_) => Ok(stopped),
        },
    )
}

/// What is at `path` below `root`: nothing, a regular file with its bytes, or an entry that is
/// not alz's to touch. Every component is opened with `O_NOFOLLOW | O_NONBLOCK`, so a link is
/// never followed and a FIFO or a device cannot block the open; what was opened is checked with
/// `fstat` on the handle that is read.
pub(super) fn probe(root: &Handle, path: &SafeRelPath) -> Result<Observed, RepoError> {
    let segments: Vec<&str> = path.segments().collect();
    let Some((name, parents)) = segments.split_last() else {
        return Ok(Observed::Absent);
    };
    let failed = |source| RepoError::io("reading", path, source);
    match folder_at(root, parents.iter().copied()).map_err(failed)? {
        Below::Stop(observed) => Ok(observed),
        Below::Folder(directory) => file_in(&directory, name).map_err(failed),
    }
}

/// `.git` directly in the root, looked at as the last component of a path is.
pub(super) fn git_entry(root: &Handle) -> io::Result<Observed> {
    file_in(root, ".git")
}

/// The last component: opened without following a link, then checked.
fn file_in(directory: &Handle, name: &str) -> io::Result<Observed> {
    match open_child_file(directory, name, Wait::Never) {
        Ok(handle) => read_regular(handle),
        Err(fault) => match fault.kind() {
            FaultKind::Missing => Ok(Observed::Absent),
            FaultKind::Link | FaultKind::NoSuchDevice | FaultKind::NotAFolder => {
                classify(directory, name)
            }
            FaultKind::Exists
            | FaultKind::NotEmpty
            | FaultKind::IsAFolder
            | FaultKind::Unsupported
            | FaultKind::Other => Err(fault.into()),
        },
    }
}

fn read_regular(handle: Handle) -> io::Result<Observed> {
    match require_regular(&handle) {
        Ok(status) => {
            let executable = status.executable_by_owner();
            match read_at_most(into_file(handle), MAX_COMPARED_BYTES) {
                Ok(bytes) => Ok(Observed::Regular { bytes, executable }),
                Err(ReadError::TooLarge) => Ok(Observed::TooLarge),
                Err(other) => Err(unexpected(other)),
            }
        }
        Err(ReadError::NotRegular) => Ok(Observed::NotRegular),
        Err(other) => Err(unexpected(other)),
    }
}

fn unexpected(error: ReadError) -> io::Error {
    match error {
        ReadError::Io(source) => source,
        ReadError::Missing | ReadError::NotRegular | ReadError::TooLarge => {
            io::Error::other("an unexpected state of the entry")
        }
    }
}
