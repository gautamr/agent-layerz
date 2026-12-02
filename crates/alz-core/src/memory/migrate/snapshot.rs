//! What the target folder holds when the plan is made (spec §7.14 "The plan"): its note files by
//! name, each reduced to the digests the plan compares, and its `MEMORY.md`. The target is the
//! project store, or one account folder's key folder (decision-52).

use std::collections::BTreeMap;

use thiserror::Error;

use super::provenance::provenance_stripped;
use crate::memory::migrate::{NoteDigest, NoteName, recorded_hash, unedited_copy_of};

/// A note file of the target folder: the digest of its bytes, the digest it records as its
/// source's, the digest of the note it is an unedited copy of, and the digest of its bytes
/// without alz's provenance key lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StoreFile {
    digest: NoteDigest,
    recorded: Option<NoteDigest>,
    original: Option<NoteDigest>,
    stripped: NoteDigest,
}

impl StoreFile {
    /// The file whose bytes are `bytes`.
    #[must_use]
    pub fn of(bytes: &[u8]) -> Self {
        Self {
            digest: NoteDigest::of(bytes),
            recorded: recorded_hash(bytes),
            original: unedited_copy_of(bytes),
            stripped: NoteDigest::of(&provenance_stripped(bytes)),
        }
    }

    /// Whether this file, in the target folder, counts as the same note as `source` (spec §7.14
    /// "The plan", "Round trips"), in either direction of a migration:
    /// 1. their bytes are equal;
    /// 2. this file records the source's SHA-256: it is a copy of the source, perhaps edited
    ///    since, and the target keeps the version it has;
    /// 3. the source is an unedited copy of the note this file is;
    /// 4. the source is an unedited copy of the note this file is a copy of (perhaps edited since,
    ///    perhaps from another path): the source adds nothing but alz's provenance keys, so
    ///    nothing is lost;
    /// 5. the source records the SHA-256 of this file, or the hash this file records, and the two
    ///    are equal once the lines of alz's two provenance keys are taken out: a copy whose
    ///    original had such lines of its own, which provenance drops, differs from it in nothing
    ///    else.
    ///
    /// A source that was edited after it was copied is none of these, so it is kept both ways.
    #[must_use]
    pub fn is_same_as(&self, source: &Self) -> bool {
        self.digest == source.digest
            || self.recorded == Some(source.digest)
            || source
                .original
                .is_some_and(|original| original == self.digest || Some(original) == self.recorded)
            || (source.stripped == self.stripped
                && source.recorded.is_some_and(|recorded| {
                    recorded == self.digest || Some(recorded) == self.recorded
                }))
    }
}

/// A snapshot that does not describe one target folder. The error holds no input.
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

/// The target's index file: its actual name (`MEMORY.md`, or a case variant such as `memory.md`
/// that the target already has) and its bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct HeldIndex {
    name: NoteName,
    bytes: Vec<u8>,
}

/// What the target holds as its index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
enum IndexState {
    /// No file named like the index.
    #[default]
    Absent,
    /// A regular file, read.
    Held(HeldIndex),
    /// A file named like the index that must not be replaced (a link, or not a regular file), so
    /// nothing is merged into it and its bytes are not known.
    NotReplaceable(NoteName),
}

/// The target's files and index.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StoreSnapshot {
    files: BTreeMap<NoteName, StoreFile>,
    index: IndexState,
}

impl StoreSnapshot {
    /// A snapshot of the note files directly in the target and its index file, when it has one.
    /// `index` is the file's actual name and bytes: a target that has `memory.md` passes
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
        let files = Self::note_files(files)?;
        match index {
            Some((name, _)) if !name.is_index() => Err(SnapshotError::NotAnIndexName),
            index => Ok(Self {
                files,
                index: index.map_or(IndexState::Absent, |(name, bytes)| {
                    IndexState::Held(HeldIndex { name, bytes })
                }),
            }),
        }
    }

    /// A snapshot whose index file, named `index`, must not be replaced because it is a link or
    /// not a regular file (spec §7.14 "Moving memory back to an account"): the plan copies the
    /// notes, merges nothing and says why.
    ///
    /// # Errors
    ///
    /// As [`StoreSnapshot::new`].
    pub fn with_unreplaceable_index(
        files: impl IntoIterator<Item = (NoteName, StoreFile)>,
        index: NoteName,
    ) -> Result<Self, SnapshotError> {
        let files = Self::note_files(files)?;
        if index.is_index() {
            Ok(Self {
                files,
                index: IndexState::NotReplaceable(index),
            })
        } else {
            Err(SnapshotError::NotAnIndexName)
        }
    }

    fn note_files(
        files: impl IntoIterator<Item = (NoteName, StoreFile)>,
    ) -> Result<BTreeMap<NoteName, StoreFile>, SnapshotError> {
        let files: BTreeMap<NoteName, StoreFile> = files.into_iter().collect();
        if files.keys().any(NoteName::is_index) {
            Err(SnapshotError::IndexListedAsNote)
        } else {
            Ok(files)
        }
    }

    pub(super) const fn files(&self) -> &BTreeMap<NoteName, StoreFile> {
        &self.files
    }

    /// The bytes of the index, when it is a regular file that was read.
    pub(super) fn index(&self) -> Option<&[u8]> {
        match &self.index {
            IndexState::Held(held) => Some(held.bytes.as_slice()),
            IndexState::Absent | IndexState::NotReplaceable(_) => None,
        }
    }

    /// The name the target's index has, which a merge writes to; `None` when it has none.
    pub(super) fn index_name(&self) -> Option<&NoteName> {
        match &self.index {
            IndexState::Held(held) => Some(&held.name),
            IndexState::NotReplaceable(name) => Some(name),
            IndexState::Absent => None,
        }
    }

    /// Whether the index file exists and must not be replaced.
    pub(super) const fn index_is_not_replaceable(&self) -> bool {
        matches!(self.index, IndexState::NotReplaceable(_))
    }
}
