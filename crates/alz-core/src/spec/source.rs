//! The port through which the spec rules reach the store (spec §9.6 "Untrusted content", "Read
//! limits"). `alz-core` calls it and does no I/O itself; `alz-io` implements it over the
//! repository-root capability, which opens every component without following a link, bounds every
//! file and writes nothing.

use std::io::ErrorKind;

use thiserror::Error;

use crate::path::SafeRelPath;

/// What an entry of a folder is, looked at without following a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryKind {
    /// A folder.
    Folder,
    /// A regular file.
    File,
    /// A symbolic link (on Windows any reparse point), which is never followed.
    Link,
    /// A pipe, a socket, a device or anything else.
    Other,
}

/// One entry of a folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedEntry {
    /// The name; one that is not valid Unicode is written with replacement characters.
    pub name: String,
    /// What the entry is.
    pub kind: EntryKind,
}

/// What listing a folder gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Listing {
    /// There is nothing at the path.
    Missing,
    /// The path is not a folder: a file, a link or something else.
    NotAFolder(EntryKind),
    /// The folder holds more entries than the limit given, so none is returned.
    TooMany,
    /// The entries, in any order.
    Entries(Vec<ListedEntry>),
}

/// What reading a file gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contents {
    /// The whole file: a regular file of at most 1048576 bytes, valid UTF-8.
    Text(String),
    /// The path is a link, which is not followed.
    Link,
    /// A regular file of more than 1048576 bytes, which is not read.
    TooLarge,
    /// A regular file that is not valid UTF-8.
    NotUtf8,
    /// Not a regular file: a folder, a pipe or a device.
    NotRegular,
    /// Gone since it was listed.
    Missing,
}

/// Whether a path names something inside the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// A regular file or a folder, reached without a link.
    Present,
    /// Nothing, or a link, or something else.
    Absent,
}

/// The operating system failed while the store was read: the run cannot say what the store holds.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("cannot read {path}: {kind}")]
pub struct SourceFailure {
    /// The path from the repository root.
    pub path: String,
    /// What failed.
    pub kind: ErrorKind,
}

/// Reads the store. A path is a [`SafeRelPath`] from the repository root: a `/`-separated path with
/// no empty, `.`, `..` or `.git` segment, so a reader that opens it segment by segment cannot leave
/// the repository. The segments the walk asks for are names that passed a grammar of §9.6 or are
/// fixed texts of it.
pub trait SpecSource {
    /// Lists the folder at `folder`; `TooMany` when it holds more than `limit` entries.
    ///
    /// # Errors
    ///
    /// [`SourceFailure`] when the operating system fails.
    fn list(&mut self, folder: &SafeRelPath, limit: usize) -> Result<Listing, SourceFailure>;

    /// Reads the file at `file`, at most 1048576 bytes.
    ///
    /// # Errors
    ///
    /// [`SourceFailure`] when the operating system fails.
    fn read(&mut self, file: &SafeRelPath) -> Result<Contents, SourceFailure>;

    /// Whether `path` names a regular file or a folder, reached without a link.
    ///
    /// # Errors
    ///
    /// [`SourceFailure`] when the operating system fails.
    fn look(&mut self, path: &SafeRelPath) -> Result<Presence, SourceFailure>;
}
