//! The block that alz keeps inside a file it does not own (`.gitignore`, `.gitattributes`; spec
//! §4.3): found between two marker lines, replaced whole, and every byte outside it kept. Text in,
//! text out; the writer reads and writes the file.
//!
//! A marker is a whole line, with an optional carriage return before its line feed: a comment that
//! holds the marker text in the middle of a line is not one. A file with a start line that has no
//! end line, an end line that has no start line, a start line before the previous block's end, or
//! two blocks is [`BrokenBlock`]: nothing is replaced or removed in it, because the lines between
//! such markers may be the user's own.

use thiserror::Error;

/// Text whose marker lines do not make one block.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
#[error("the block's start and end lines are missing, repeated or out of order")]
pub struct BrokenBlock;

/// The marker lines of one kind of block.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Markers {
    /// The start lines a block can open with: the current line and any earlier one, each whole.
    pub starts: &'static [&'static str],
    /// The end lines a block can close with, each whole.
    pub ends: &'static [&'static str],
}

/// Where the markers of a text say the block is.
enum Found {
    /// No marker line.
    Nowhere,
    /// One block: the byte of its start line and the byte after its end line, line end included.
    Block(usize, usize),
}

impl Markers {
    /// `text` with its block replaced by `block`, or with `block` added at the end. `block` is the
    /// whole block, its marker lines and the line feed that ends the last one included. A line
    /// feed is added before a new block when the text before it does not end with one.
    ///
    /// # Errors
    ///
    /// [`BrokenBlock`] when the marker lines of `text` do not make one block.
    pub(crate) fn replaced(&self, text: &str, block: &str) -> Result<String, BrokenBlock> {
        let without = self.without(text)?;
        let separator = if without.is_empty() || without.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        Ok(format!("{without}{separator}{block}"))
    }

    /// `text` without its block. A carriage return before the line feed that ends a marker line
    /// belongs to the line end, so a block in a file checked out with CR LF line ends is found and
    /// removed whole. Every other byte stays.
    ///
    /// # Errors
    ///
    /// [`BrokenBlock`] when the marker lines of `text` do not make one block.
    pub(crate) fn without(&self, text: &str) -> Result<String, BrokenBlock> {
        Ok(match self.find(text)? {
            Found::Nowhere => text.to_owned(),
            Found::Block(from, to) => format!(
                "{}{}",
                text.get(..from).unwrap_or_default(),
                text.get(to..).unwrap_or_default()
            ),
        })
    }

    /// The block of `text`: every line is compared with the markers, in order.
    fn find(&self, text: &str) -> Result<Found, BrokenBlock> {
        let mut offset = 0_usize;
        let mut open: Option<usize> = None;
        let mut closed: Option<(usize, usize)> = None;
        for line in text.split_inclusive('\n') {
            let from = offset;
            offset = offset.saturating_add(line.len());
            let content = line.strip_suffix('\n').unwrap_or(line);
            let content = content.strip_suffix('\r').unwrap_or(content);
            if self.starts.contains(&content) {
                if open.is_some() || closed.is_some() {
                    return Err(BrokenBlock);
                }
                open = Some(from);
            } else if self.ends.contains(&content) {
                match (open.take(), closed) {
                    (Some(start), None) => closed = Some((start, offset)),
                    _ => return Err(BrokenBlock),
                }
            }
        }
        match (open, closed) {
            (Some(_), _) => Err(BrokenBlock),
            (None, Some((from, to))) => Ok(Found::Block(from, to)),
            (None, None) => Ok(Found::Nowhere),
        }
    }
}
