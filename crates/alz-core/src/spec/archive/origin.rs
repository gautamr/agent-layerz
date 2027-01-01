//! Where each line of a merged file came from (spec §9.6 "Archive" 6), so a finding of the merged
//! store names a path and a line that exist now.

use std::num::NonZeroU32;

use crate::spec::archive::delta::DeltaFile;

/// The origin of one line of a merged file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LineOrigin {
    /// A line of the file as it was, which the merge did not touch: its line number before the merge.
    Before(NonZeroU32),
    /// A line of a merged block: its line in `deltas.md` or `design.md`.
    Delta { file: DeltaFile, line: NonZeroU32 },
    /// A line the merge adds that no file holds: a separator, a heading, a title.
    Added,
}
