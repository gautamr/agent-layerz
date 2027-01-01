//! A file of the store as lines with their byte ranges, and the spans of its blocks and sections
//! (spec §9.6 "Archive" 4). The lines and their fenced state come from the scan the lint itself
//! uses, so a span here is the span lint read. Every function is linear in the size of the file,
//! or in the size of the span it reads.

use std::ops::Range;

use crate::spec::lines::{Bounded, Line, Scanned, scan};
use crate::spec::markdown::heading;

/// A text scanned into lines, each with the byte offset where it starts.
#[derive(Debug, Clone)]
pub(super) struct Doc<'t> {
    text: &'t str,
    scanned: Scanned<'t>,
    offsets: Vec<usize>,
}

impl<'t> Doc<'t> {
    /// Scans `text` as the lint scans a file of this kind.
    pub(super) fn of(text: &'t str, bounded: Option<Bounded>) -> Self {
        let scanned = scan(text, bounded);
        let mut offsets: Vec<usize> = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at.saturating_add(1)))
            .collect();
        offsets.truncate(scanned.lines.len());
        offsets.push(text.len());
        Self {
            text,
            scanned,
            offsets,
        }
    }

    /// The scan the lint's parsers read: the lines and the fences that did not close.
    pub(super) const fn scanned(&self) -> &Scanned<'t> {
        &self.scanned
    }

    /// How many lines the text has.
    pub(super) const fn len(&self) -> usize {
        self.scanned.lines.len()
    }

    /// The line at `index`, counted from 0.
    pub(super) fn line(&self, index: usize) -> Option<&Line<'t>> {
        self.scanned.lines.get(index)
    }

    /// All the lines.
    pub(super) fn lines(&self) -> &[Line<'t>] {
        &self.scanned.lines
    }

    /// The byte range of the lines in `range`, each with its own line end.
    pub(super) fn byte_range(&self, range: Range<usize>) -> Range<usize> {
        self.offsets
            .get(range.start)
            .zip(self.offsets.get(range.end))
            .map_or(0..0, |(from, to)| *from..*to)
    }

    /// The bytes of the lines in `range`, each with its own line end.
    pub(super) fn bytes(&self, range: Range<usize>) -> &'t str {
        self.text.get(self.byte_range(range)).unwrap_or_default()
    }

    /// The line end of the line at `index`: what follows its text, up to the next line. It is empty
    /// for a last line that has none.
    pub(super) fn line_end(&self, index: usize) -> &'t str {
        self.line(index)
            .zip(
                self.offsets
                    .get(index)
                    .zip(self.offsets.get(index.saturating_add(1))),
            )
            .and_then(|(line, (from, to))| self.text.get(from.saturating_add(line.text.len())..*to))
            .unwrap_or_default()
    }

    /// The indexes of the headings of level `up_to` or above (level 1 to `up_to`) outside fenced
    /// code, in order.
    pub(super) fn headings_up_to(&self, up_to: u8) -> Vec<usize> {
        self.scanned
            .lines
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                !line.fenced && heading(line.text).is_some_and(|h| h.level <= up_to)
            })
            .map(|(at, _)| at)
            .collect()
    }

    /// The index of the line after the last line in `range` that is not blank, or `range.start`
    /// when every line of it is.
    pub(super) fn after_last_non_blank(&self, range: Range<usize>) -> usize {
        let start = range.start;
        range
            .rev()
            .find(|index| self.line(*index).is_some_and(|line| !line.is_blank()))
            .map_or(start, |index| index.saturating_add(1))
    }
}

/// The lines of a block (spec §9.6 "Archive" 4): its *span* runs from its heading to the next
/// heading of level 1 to 3 outside fenced code or the end of the file, and its *content* to its
/// last line that is not blank.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Span {
    /// The index of the heading line.
    pub heading: usize,
    /// The index after the last line of the content.
    pub content_end: usize,
    /// The index after the last line of the span.
    pub end: usize,
}

impl Span {
    /// The span of the block whose heading is the line at `heading`, given the indexes of the headings
    /// of level 1 to 3 of the file, which `Doc::headings_up_to(3)` gives.
    pub(super) fn of(doc: &Doc<'_>, boundaries: &[usize], heading: usize) -> Self {
        let next = boundaries.partition_point(|at| *at <= heading);
        let end = boundaries.get(next).copied().unwrap_or(doc.len());
        let content_end = doc
            .after_last_non_blank(heading..end)
            .max(heading.saturating_add(1));
        Self {
            heading,
            content_end,
            end,
        }
    }

    /// The lines of the content.
    pub(super) const fn content(&self) -> Range<usize> {
        self.heading..self.content_end
    }
}

/// A section of a file: the line of its heading of level 2 and the index after its last line, which
/// is the next heading of level 1 or 2 outside fenced code or the end of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Section {
    /// The index of the heading line.
    pub heading: usize,
    /// The index after the last line.
    pub end: usize,
}

impl Section {
    /// The sections headed `## <name>`, in order.
    pub(super) fn all(doc: &Doc<'_>, name: &str) -> Vec<Self> {
        let boundaries = doc.headings_up_to(2);
        boundaries
            .iter()
            .enumerate()
            .filter(|(_, at)| {
                doc.line(**at)
                    .and_then(|line| heading(line.text))
                    .is_some_and(|found| found.level == 2 && found.text == name)
            })
            .map(|(nth, at)| Self {
                heading: *at,
                end: boundaries
                    .get(nth.saturating_add(1))
                    .copied()
                    .unwrap_or(doc.len()),
            })
            .collect()
    }

    /// Where blocks are added: after the last line of the section that is not blank, or after its
    /// heading when it has none.
    pub(super) fn insertion_point(&self, doc: &Doc<'_>) -> usize {
        let after_heading = self.heading.saturating_add(1);
        doc.after_last_non_blank(after_heading..self.end)
    }
}

#[cfg(test)]
mod tests {
    use super::{Doc, Section, Span};

    fn doc(text: &str) -> Doc<'_> {
        Doc::of(text, None)
    }

    #[test]
    fn a_line_knows_its_bytes_and_its_own_line_end() {
        let text = "a\r\nb\n\nc";
        let found = doc(text);
        assert_eq!(found.len(), 4);
        assert_eq!(found.bytes(0..2), "a\r\nb\n");
        assert_eq!(found.bytes(3..4), "c");
        assert_eq!(found.line_end(0), "\r\n");
        assert_eq!(found.line_end(1), "\n");
        assert_eq!(found.line_end(3), "");
        assert_eq!(doc("x\n").bytes(0..1), "x\n");
        assert_eq!(doc("").len(), 0);
    }

    #[test]
    fn a_span_runs_to_the_next_heading_and_its_content_to_its_last_line_that_is_not_blank() {
        let found = doc("## R\n\n### A\ntext\n\n```\n### not\n```\n\n### B\nz\n## N\nn\n");
        let boundaries = found.headings_up_to(3);
        assert_eq!(boundaries, [0, 2, 9, 11]);
        let a = Span::of(&found, &boundaries, 2);
        assert_eq!((a.heading, a.content_end, a.end), (2, 8, 9));
        let b = Span::of(&found, &boundaries, 9);
        assert_eq!((b.heading, b.content_end, b.end), (9, 11, 11));
    }

    #[test]
    fn a_section_ends_at_the_next_heading_of_level_one_or_two_and_adds_after_its_last_line() {
        let found = doc("# t\n## Requirements\n\n### A\nx\n\n## Notes\nn\n## Requirements\n\n");
        let sections = Section::all(&found, "Requirements");
        assert_eq!(sections.len(), 2);
        let first = sections.first().copied().expect("one");
        assert_eq!((first.heading, first.end), (1, 6));
        assert_eq!(first.insertion_point(&found), 5);
        let last = sections.last().copied().expect("two");
        assert_eq!(last.insertion_point(&found), 9);
    }
}
