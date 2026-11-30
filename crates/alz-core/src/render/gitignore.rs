//! The managed block of `.gitignore` (spec §4.3 "The `.gitignore` block"): with
//! `commit_generated: false` the generated paths are listed between two marker lines, and the
//! text outside the block is kept byte for byte. Text in, text out; the writer reads and writes
//! the file.

pub use crate::render::managed_block::BrokenBlock;
use crate::render::managed_block::Markers;
use crate::render::tree::FileTree;

/// The first line of the block.
pub const BLOCK_START: &str = "# >>> agent-layerz generated (do not edit this block)";
/// The last line of the block.
pub const BLOCK_END: &str = "# <<< agent-layerz generated";

/// The marker lines a block can have: the current name and the earlier one.
const MARKERS: Markers = Markers {
    starts: &[
        "# >>> agent-layerz generated (do not edit this block)",
        "# >>> agent-layers generated (do not edit this block)",
    ],
    ends: &[
        "# <<< agent-layerz generated",
        "# <<< agent-layers generated",
    ],
};

/// Whether the generated files are committed (§8.3 `commit_generated`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Generated {
    /// `commit_generated: true`: no block.
    Committed,
    /// `commit_generated: false`: a block listing the generated paths.
    Ignored,
}

/// `current` with its managed block replaced by the block for `tree` when `generated` is
/// [`Generated::Ignored`], or removed when it is [`Generated::Committed`].
///
/// The block, current or earlier, is found by its marker lines, each a whole line with an optional
/// carriage return: from the start line to the end line and the line end after it. A line feed is
/// added before a new block when the text before it does not end with one. Every other byte
/// stays.
///
/// # Errors
///
/// [`BrokenBlock`] when the marker lines of `current` do not make one block (a start without an
/// end, an end without a start, a start before an end, two blocks); nothing is changed then.
pub fn synced(current: &str, tree: &FileTree, generated: Generated) -> Result<String, BrokenBlock> {
    match generated {
        Generated::Committed => MARKERS.without(current),
        Generated::Ignored => {
            let lines = tree
                .paths()
                .map(|path| format!("/{path}"))
                .collect::<Vec<_>>()
                .join("\n");
            MARKERS.replaced(current, &format!("{BLOCK_START}\n{lines}\n{BLOCK_END}\n"))
        }
    }
}

#[cfg(test)]
mod tests;
