//! One entry of a listed folder.

use std::ffi::{OsStr, OsString};

use crate::sys::EntryKind;

/// A name in a listed folder and what the listing says it is. The names `.` and `..` are listed
/// like any other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ListedEntry {
    name: OsString,
    kind: Option<EntryKind>,
}

impl ListedEntry {
    /// An entry called `name`; `kind` is `None` when the file system does not say in the listing.
    pub(super) const fn new(name: OsString, kind: Option<EntryKind>) -> Self {
        Self { name, kind }
    }

    /// The name, as the file system holds it.
    pub(crate) fn name(&self) -> &OsStr {
        &self.name
    }

    /// The name, taken.
    pub(crate) fn into_name(self) -> OsString {
        self.name
    }

    /// What the listing says the entry is; `None` when it does not say, and the entry has to be
    /// asked about.
    pub(crate) const fn kind(&self) -> Option<EntryKind> {
        self.kind
    }
}
