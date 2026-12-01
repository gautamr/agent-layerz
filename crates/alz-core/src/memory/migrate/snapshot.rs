//! What the store holds when the plan is made (spec §7.14 "The plan"): its note files by name,
//! each reduced to the two digests the plan compares, and its `MEMORY.md`.

use std::collections::BTreeMap;

use thiserror::Error;

use crate::memory::migrate::{NoteDigest, NoteName, recorded_hash};

/// A note file of the store: the digest of its bytes and the digest it records as the source's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreFile {
    digest: NoteDigest,
    recorded: Option<NoteDigest>,
}

impl StoreFile {
    /// The file whose bytes are `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self {
            digest: NoteDigest::of(bytes),
            recorded: recorded_hash(bytes),
        }
    }

    /// Whether this file counts as the same as a source note with the digest `source`: its bytes
    /// or its recorded hash match (spec §7.14 "The plan").
    #[must_use]
    pub fn holds(&self, source: &NoteDigest) -> bool {
        self.digest == *source || self.recorded.as_ref() == Some(source)
    }
}

/// A snapshot that does not describe one store folder. The error holds no input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum SnapshotError {
    /// The name given for the index does not fold to `MEMORY.md`.
    #[error("the index's name is not MEMORY.md or a case variant of it")]
    NotAnIndexName,
    /// A file that folds to `MEMORY.md` is listed among the note files: it is the index, or one of
    /// two files that are the same name to the file system, and the snapshot cannot say which.
    #[error("a file named like the index is listed among the note files")]
    IndexListedAsNote,
}

/// The store's index file: its actual name (`MEMORY.md`, or a case variant such as `memory.md`
/// that the store already has) and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct StoreIndex {
    name: NoteName,
    bytes: Vec<u8>,
}

/// The store's files and index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoreSnapshot {
    files: BTreeMap<NoteName, StoreFile>,
    index: Option<StoreIndex>,
}

impl StoreSnapshot {
    /// A snapshot of the note files directly in the store and its index file, when it has one.
    /// `index` is the file's actual name and bytes: a store that has `memory.md` passes
    /// `memory.md`, and the plan merges into that name, so on a file system that ignores case the
    /// write replaces the index and no other file. `files` holds every other note.
    ///
    /// # Errors
    ///
    /// [`SnapshotError::NotAnIndexName`] when `index` is named like no index, and
    /// [`SnapshotError::IndexListedAsNote`] when a file in `files` is named like the index (so
    /// that two files could be the same file), which the caller must pass as `index` or report.
    pub fn new(
        files: impl IntoIterator<Item = (NoteName, StoreFile)>,
        index: Option<(NoteName, Vec<u8>)>,
    ) -> Result<Self, SnapshotError> {
        let files: BTreeMap<NoteName, StoreFile> = files.into_iter().collect();
        if files.keys().any(NoteName::is_index) {
            return Err(SnapshotError::IndexListedAsNote);
        }
        match index {
            Some((name, _)) if !name.is_index() => Err(SnapshotError::NotAnIndexName),
            index => Ok(Self {
                files,
                index: index.map(|(name, bytes)| StoreIndex { name, bytes }),
            }),
        }
    }

    pub(super) const fn files(&self) -> &BTreeMap<NoteName, StoreFile> {
        &self.files
    }

    pub(super) fn index(&self) -> Option<&[u8]> {
        self.index.as_ref().map(|index| index.bytes.as_slice())
    }

    /// The name the store's index has, which a merge writes to; `MEMORY.md` when it has none.
    pub(super) fn index_name(&self) -> Option<&NoteName> {
        self.index.as_ref().map(|index| &index.name)
    }
}
