//! What the lint rules keep of a file once it is read: ids with their lines, not text. The model is
//! shared with `alz spec trace` and `alz spec archive`, which read the same files.

use std::num::NonZeroU32;

use crate::spec::names::{CommitId, ReqId};

/// A requirement block: its id, the line of its heading and, in MODIFIED and REMOVED, the commit
/// its `Based on:` line names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The requirement's id.
    pub id: ReqId,
    /// The line of the heading.
    pub line: NonZeroU32,
    /// The commit the delta was written against, when its line is valid.
    pub based_on: Option<CommitId>,
}

/// A section of a `deltas.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Section {
    /// `## ADDED`.
    Added,
    /// `## MODIFIED`.
    Modified,
    /// `## REMOVED`.
    Removed,
}

impl Section {
    /// The heading text of the section.
    #[must_use]
    pub const fn heading(self) -> &'static str {
        match self {
            Self::Added => "ADDED",
            Self::Modified => "MODIFIED",
            Self::Removed => "REMOVED",
        }
    }
}

/// The blocks of one `deltas.md`, by section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Deltas {
    /// The blocks, in file order, with the section each stands in.
    pub blocks: Vec<(Section, Block)>,
}

/// An id and the line it was named on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdAt {
    /// The id.
    pub id: ReqId,
    /// The line.
    pub line: NonZeroU32,
}
