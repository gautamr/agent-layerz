//! What the store holds when the plan is made (spec §7.14 "The plan"): its note files by name,
//! each reduced to the two digests the plan compares, and its `MEMORY.md`.

use std::collections::BTreeMap;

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

/// The store's files and index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoreSnapshot {
    files: BTreeMap<NoteName, StoreFile>,
    index: Option<Vec<u8>>,
}

impl StoreSnapshot {
    /// A snapshot of the note files directly in the store and the bytes of its `MEMORY.md`, when
    /// it has one. A file named `MEMORY.md` in `files` is ignored: the index is `index`.
    #[must_use]
    pub fn new(
        files: impl IntoIterator<Item = (NoteName, StoreFile)>,
        index: Option<Vec<u8>>,
    ) -> Self {
        Self {
            files: files
                .into_iter()
                .filter(|(name, _)| !name.is_index())
                .collect(),
            index,
        }
    }

    pub(super) const fn files(&self) -> &BTreeMap<NoteName, StoreFile> {
        &self.files
    }

    pub(super) fn index(&self) -> Option<&[u8]> {
        self.index.as_deref()
    }
}
