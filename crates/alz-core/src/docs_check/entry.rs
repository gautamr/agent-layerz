//! What the repository holds, as values: the listing the rules read (spec §9.5 "What the check
//! reads").

/// Where in scope an entry lies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// Directly in the repository root: a root file or a root folder.
    Root,
    /// At any depth in a doc folder of `docs.folders`.
    DocFolder,
}

/// What reading a doc gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DocText {
    /// The whole file, valid UTF-8, at most 1048576 bytes.
    Text(String),
    /// A file longer than 1048576 bytes, which was not read (DOC902).
    TooLarge,
    /// A file that is not valid UTF-8 (DOC903).
    NotUtf8,
}

/// What was read of a regular file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Contents {
    /// Nothing: the check has no use for the file's bytes.
    NotRead,
    /// At most the first 16 bytes of a file that is not a doc (DOC106).
    Head(Vec<u8>),
    /// A doc.
    Doc(DocText),
}

/// What an entry is, looked at without following a link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum What {
    /// A folder.
    Folder,
    /// A symbolic link, which is never followed (DOC901).
    Link,
    /// A pipe, a socket, a device or anything else that is no file, folder or link.
    Other,
    /// An entry the operating system would not let alz read.
    Unreadable,
    /// A regular file, and what was read of it.
    File(Contents),
}

/// One entry of the root or of a doc folder, as the walk found it. The path is from the repository
/// root with `/` between segments; a name that is not valid Unicode is written with replacement
/// characters, which is only how it is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    path: String,
    origin: Origin,
    what: What,
}

impl Entry {
    /// An entry at `path`.
    #[must_use]
    pub fn new(path: impl Into<String>, origin: Origin, what: What) -> Self {
        Self {
            path: path.into(),
            origin,
            what,
        }
    }

    /// The path from the repository root.
    #[must_use]
    pub fn path(&self) -> &str {
        &self.path
    }

    /// Where in scope the entry lies.
    #[must_use]
    pub const fn origin(&self) -> Origin {
        self.origin
    }

    /// What the entry is.
    #[must_use]
    pub const fn what(&self) -> &What {
        &self.what
    }

    /// The last segment of the path.
    #[must_use]
    pub fn name(&self) -> &str {
        self.path.rsplit('/').next().unwrap_or(&self.path)
    }
}
