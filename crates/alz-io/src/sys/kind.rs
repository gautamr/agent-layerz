//! What a name in a folder is.

/// What an entry is, looked at without following a link.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum EntryKind {
    /// A folder.
    Folder,
    /// A regular file.
    RegularFile,
    /// A link.
    Link,
    /// A pipe, a socket, a device or anything else that is not a file, a folder or a link.
    Other,
}
