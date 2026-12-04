//! Reading a regular file below a directory handle, never through a link (decision-27).

use std::io::Read;

use alz_core::path::SafeRelPath;

use crate::fs::read_error::ReadError;
use crate::sys::{
    EntryKind, Fault, FaultKind, Handle, Status, Wait, duplicate, into_file, open_child_file,
    open_child_folder, status_of,
};

/// Reads the regular file at `path` below `root`, at most `cap` bytes.
///
/// Every component is opened relative to the handle before it, with `O_NOFOLLOW`, so no link is
/// followed. Every component, the file included, is opened with `O_NONBLOCK`, so a pipe or a
/// device cannot block the open wherever it lies in the path, and the file with `O_NOCTTY`, so a
/// terminal device never becomes the process's controlling terminal. What was opened is checked
/// with `fstat` on that handle: only a regular file is read (decision-27, amended). `st_size` is
/// not trusted: at most `cap + 1` bytes are read, and the file is refused when the last of them
/// arrives.
///
/// # Errors
///
/// [`ReadError::Missing`] when a component does not exist, [`ReadError::NotRegular`] when the
/// last component is a link, a folder or anything else but a regular file (or an earlier one is a
/// link or not a folder), [`ReadError::TooLarge`] when the file is longer than `cap` bytes, and
/// [`ReadError::Io`] for any other failure.
pub(super) fn read_file_below(
    root: &Handle,
    path: &SafeRelPath,
    cap: usize,
) -> Result<Vec<u8>, ReadError> {
    let segments: Vec<&str> = path.segments().collect();
    read_segments_below(root, &segments, cap).map(|read| read.bytes)
}

/// A regular file that was read: its bytes, and what `fstat` said about the handle they came
/// from, so a caller can judge the owner and the mode of the very file it read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadFile {
    bytes: Vec<u8>,
    owner: u32,
    writable_by_group_or_others: bool,
}

impl ReadFile {
    /// The content, at most the cap that was asked for.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// The content, taken.
    #[must_use]
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }

    /// The user id that owns the file.
    #[must_use]
    pub const fn owner(&self) -> u32 {
        self.owner
    }

    /// Whether group or others can write the file.
    #[must_use]
    pub const fn writable_by_group_or_others(&self) -> bool {
        self.writable_by_group_or_others
    }
}

/// [`read_file_below`] for the components as they are, with the owner and mode of the file. A
/// component that is `.` or `..` is refused: only names are opened.
pub(super) fn read_segments_below(
    root: &Handle,
    segments: &[&str],
    cap: usize,
) -> Result<ReadFile, ReadError> {
    if segments.iter().any(|name| matches!(*name, "." | "..")) {
        return Err(ReadError::NotRegular);
    }
    let (name, parents) = segments.split_last().ok_or(ReadError::Missing)?;
    let directory = parents.iter().try_fold(
        duplicate(root).map_err(ReadError::Io)?,
        |directory, segment| open_child_folder(&directory, segment).map_err(refusal_of_open),
    )?;
    let file = open_child_file(&directory, name, Wait::Never).map_err(refusal_of_open)?;
    let status = regular_status(&file)?;
    read_at_most(into_file(file), cap).map(|bytes| ReadFile {
        bytes,
        owner: status.owner(),
        writable_by_group_or_others: status.writable_by_group_or_others(),
    })
}

/// What a refused open of a component is. The refusal of a link surfaces as `ELOOP` (or `ENOTDIR`
/// for a folder), which is [`ReadError::NotRegular`].
fn refusal_of_open(fault: Fault) -> ReadError {
    let kind = fault.kind();
    if kind == FaultKind::Missing {
        ReadError::Missing
    } else if matches!(kind, FaultKind::Link | FaultKind::NotAFolder) {
        ReadError::NotRegular
    } else {
        ReadError::Io(fault.into())
    }
}

/// The trust check of decision-27: `fstat` on the handle that is read, never on a name. It gives
/// the owner and the permissions of what it checked.
pub(super) fn require_regular(file: &Handle) -> Result<Status, ReadError> {
    regular_status(file)
}

fn regular_status(file: &Handle) -> Result<Status, ReadError> {
    let status = status_of(file).map_err(|fault| ReadError::Io(fault.into()))?;
    match status.kind() {
        EntryKind::RegularFile => Ok(status),
        EntryKind::Folder | EntryKind::Link | EntryKind::Other => Err(ReadError::NotRegular),
    }
}

/// Reads `source` to its end, taking at most `cap + 1` bytes, and refuses it when the last of
/// those arrives. The source's own size is never consulted.
pub(super) fn read_at_most(source: impl Read, cap: usize) -> Result<Vec<u8>, ReadError> {
    let limit = u64::try_from(cap).map_or(u64::MAX, |cap| cap.saturating_add(1));
    let mut bytes = Vec::new();
    source
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(ReadError::Io)?;
    if bytes.len() > cap {
        Err(ReadError::TooLarge)
    } else {
        Ok(bytes)
    }
}
