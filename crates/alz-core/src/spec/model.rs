//! What the lint rules keep of a file once it is read: ids with their lines, not text. The model is
//! shared with `alz spec trace` and `alz spec archive`, which read the same files.

use std::num::NonZeroU32;

use crate::spec::names::{BoardId, ElementId, ReqId};

/// A requirement block: its id and the line of its heading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// The requirement's id.
    pub id: ReqId,
    /// The line of the heading.
    pub line: NonZeroU32,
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
    /// The parent task that a `Board:` line between the heading and the first section names, which
    /// only a change without `proposal.md` may hold.
    pub board: Option<BoardId>,
}

/// An `Addresses:` line and the requirement ids it lists (spec §9.6 "Design").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Citation {
    /// The line of the `Addresses:` line.
    pub line: NonZeroU32,
    /// The ids it lists, in order.
    pub ids: Vec<ReqId>,
}

/// An element block: its id, the line of its heading and the `Addresses:` lines it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Element {
    /// The element's id.
    pub id: ElementId,
    /// The line of the heading.
    pub line: NonZeroU32,
    /// The citations of its `Addresses:` lines.
    pub citations: Vec<Citation>,
}

/// What a `design.md` keeps: the elements of its architecture sections with the section each
/// stands in, and the citations of its prose.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Design {
    /// The element blocks, in file order.
    pub elements: Vec<(Section, Element)>,
    /// The `Addresses:` lines outside the element blocks.
    pub prose: Vec<Citation>,
}

/// What an `architecture.md` keeps: the element blocks of its `## Elements` section.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Architecture {
    /// The element blocks, in file order.
    pub elements: Vec<Element>,
}

/// An id and the line it was named on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdAt {
    /// The id.
    pub id: ReqId,
    /// The line.
    pub line: NonZeroU32,
}
