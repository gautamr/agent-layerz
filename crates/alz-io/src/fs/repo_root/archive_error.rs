//! Why `alz spec archive` did not write (spec §9.6 "Archive"): the errors of the lock, of the checks
//! before the first write and of a write. Each names a path of the store, which is typed or made
//! of typed names, and a fixed sentence.

use std::io;

use thiserror::Error;

/// A refusal or a failure of the locked write protocol. Every one is the error `spec` at its
/// [`path`](Self::path) with its message.
#[derive(Debug, Error)]
pub enum ArchiveError {
    /// Another process holds the lock on `specs/`.
    #[error("another alz spec archive is running")]
    Busy,
    /// `specs/` cannot be opened: it is a link, is not a folder, or the system refuses.
    #[error("cannot open specs/: {0}")]
    Open(#[source] io::Error),
    /// The lock on `specs/` cannot be taken, or `specs/` cannot be opened to take it.
    #[error("cannot lock specs/: {0}")]
    Lock(#[source] io::Error),
    /// A file, folder or name is not as the run read it.
    #[error("changed since it was read; run alz spec archive again")]
    Changed {
        /// The path, from the repository root.
        path: String,
    },
    /// A file to rewrite has more than one name.
    #[error("has more than one link; archive rewrites only a file with one")]
    Linked {
        /// The path, from the repository root.
        path: String,
    },
    /// A file to rewrite belongs to another user.
    #[error("belongs to another user; archive rewrites only files of the user who runs it")]
    Foreign {
        /// The path, from the repository root.
        path: String,
    },
    /// A file to rewrite belongs to a group the user is not in.
    #[error(
        "belongs to a group the user who runs it is not in; archive rewrites only files whose group it can keep"
    )]
    ForeignGroup {
        /// The path, from the repository root.
        path: String,
    },
    /// The operating system failed while a file was read.
    #[error("cannot be read: {source}")]
    Read {
        /// The path, from the repository root.
        path: String,
        /// The operating system's error.
        #[source]
        source: io::Error,
    },
    /// The operating system failed while something was written.
    #[error("cannot be written: {source}")]
    Write {
        /// The path, from the repository root.
        path: String,
        /// The operating system's error.
        #[source]
        source: io::Error,
    },
}

impl ArchiveError {
    /// The path of the error: `specs/` for the lock, else the file or folder it is about.
    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::Busy | Self::Open(_) | Self::Lock(_) => "specs/",
            Self::Changed { path }
            | Self::Linked { path }
            | Self::Foreign { path }
            | Self::ForeignGroup { path }
            | Self::Read { path, .. }
            | Self::Write { path, .. } => path,
        }
    }

    /// The same failure as the error of locking: a run that writes opens `specs/` only to lock it, so
    /// a failure to open it is a lock that cannot be taken.
    #[must_use]
    pub fn while_locking(self) -> Self {
        match self {
            Self::Open(source) => Self::Lock(source),
            kept @ (Self::Busy
            | Self::Lock(_)
            | Self::Changed { .. }
            | Self::Linked { .. }
            | Self::Foreign { .. }
            | Self::ForeignGroup { .. }
            | Self::Read { .. }
            | Self::Write { .. }) => kept,
        }
    }

    pub(super) fn changed(path: &str) -> Self {
        Self::Changed {
            path: path.to_owned(),
        }
    }

    pub(super) fn read(path: &str, source: impl Into<io::Error>) -> Self {
        Self::Read {
            path: path.to_owned(),
            source: source.into(),
        }
    }

    pub(super) fn write(path: &str, source: impl Into<io::Error>) -> Self {
        Self::Write {
            path: path.to_owned(),
            source: source.into(),
        }
    }
}
