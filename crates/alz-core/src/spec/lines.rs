//! A file as lines (spec §9.6 "Markdown as alz reads it"): a line ends at a line feed, a carriage
//! return before it is dropped, and lines are counted from 1. Each line knows whether it lies in
//! a fenced code block, which every rule except the marker rule skips.

use std::num::NonZeroU32;

use crate::spec::markdown::{Heading, heading};

/// One line of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Line<'a> {
    /// The line number, counted from 1.
    pub number: NonZeroU32,
    /// The text without its line end.
    pub text: &'a str,
    /// Whether the line is part of a fenced code block, the fences included.
    pub fenced: bool,
}

impl Line<'_> {
    /// Whether the line is empty or holds only white space.
    pub fn is_blank(&self) -> bool {
        self.text.trim().is_empty()
    }
}

/// A line number for the position `at` of a file, counted from 0; a position past what a number
/// holds (no file of at most 1 MiB reaches it) is the last number.
pub(super) fn number_at(at: usize) -> NonZeroU32 {
    u32::try_from(at.saturating_add(1))
        .ok()
        .and_then(NonZeroU32::new)
        .unwrap_or(NonZeroU32::MAX)
}

/// A fence: its character and how many of them opened it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fence {
    mark: char,
    length: usize,
}

/// The fence that a line starts with, after up to three spaces: three or more backticks or tildes.
fn fence_of(text: &str) -> Option<Fence> {
    let trimmed = text.trim_start_matches(' ');
    let indent = text.len().saturating_sub(trimmed.len());
    let mark = trimmed
        .chars()
        .next()
        .filter(|mark| matches!(mark, '`' | '~'))?;
    let length = trimmed.chars().take_while(|found| *found == mark).count();
    (indent <= 3 && length >= 3).then_some(Fence { mark, length })
}

/// Where a fence must close before the next heading (spec §9.6 "Elements"): the places that hold
/// element blocks. Elsewhere a fence runs to its closing line or to the end of the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bounded {
    /// The sections `## Architecture ADDED`, `## Architecture MODIFIED` and `## Architecture
    /// REMOVED` of a `design.md`.
    DesignSections,
    /// The `## Elements` section of an `architecture.md`.
    ElementsSection,
}

impl Bounded {
    /// Whether a heading of level 1 or 2 opens such a place.
    fn opens(self, found: &Heading<'_>) -> bool {
        found.level == 2
            && match self {
                Self::DesignSections => matches!(
                    found.text,
                    "Architecture ADDED" | "Architecture MODIFIED" | "Architecture REMOVED"
                ),
                Self::ElementsSection => found.text == "Elements",
            }
    }
}

/// A fence that did not close where it had to, or at all.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Unclosed {
    /// The line that opened the fence.
    pub line: NonZeroU32,
    /// Whether it opened in a place that holds element blocks.
    pub in_element_place: bool,
}

/// A fence that is open: its kind and where it started.
#[derive(Debug, Clone, Copy)]
struct Open {
    fence: Fence,
    started: Unclosed,
}

/// The lines of a file and the fences that did not close.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Scanned<'a> {
    pub lines: Vec<Line<'a>>,
    pub unclosed: Vec<Unclosed>,
}

/// The state of a scan from line to line.
struct Scan {
    open: Option<Open>,
    in_element_place: bool,
    unclosed: Vec<Unclosed>,
}

impl Scan {
    /// One row: whether it lies in a fence. In an element place an open fence ends, unclosed,
    /// before the first line that would be a heading of level 1 to 3 outside it, so no fence hides
    /// a later element; the row is then read as if no fence were open.
    fn row(&mut self, row: &str, bounded: Option<Bounded>) -> bool {
        if let Some(open) = self.open.filter(|open| open.started.in_element_place)
            && heading(row).is_some_and(|found| found.level <= 3)
        {
            self.unclosed.push(open.started);
            self.open = None;
        }
        let seen = fence_of(row);
        let fenced = match (self.open, seen) {
            (None, None) => false,
            (None, Some(fence)) => {
                self.open = Some(Open {
                    fence,
                    started: Unclosed {
                        line: NonZeroU32::MIN,
                        in_element_place: self.in_element_place,
                    },
                });
                true
            }
            (Some(open), Some(closing))
                if closing.mark == open.fence.mark && closing.length >= open.fence.length =>
            {
                self.open = None;
                true
            }
            (Some(_), _) => true,
        };
        if let Some(bounded) = bounded
            && !fenced
            && let Some(found) = heading(row).filter(|found| found.level <= 2)
        {
            self.in_element_place = bounded.opens(&found);
        }
        fenced
    }
}

/// The lines of `text`, with the fenced ones marked.
pub(super) fn lines(text: &str) -> Vec<Line<'_>> {
    scan(text, None).lines
}

/// The lines of `text` with the fenced ones marked, and the fences that did not close. With
/// `bounded`, a fence that opens in an element place must close before the next line that would
/// be a heading of level 1 to 3 outside it; any other fence closes by the end of the file.
/// One pass, in time linear in the size of the text.
pub(super) fn scan(text: &str, bounded: Option<Bounded>) -> Scanned<'_> {
    let mut rows: Vec<&str> = text.split('\n').collect();
    if rows.last().is_some_and(|last| last.is_empty()) {
        rows.pop();
    }
    let mut state = Scan {
        open: None,
        in_element_place: false,
        unclosed: Vec::new(),
    };
    let mut lines = Vec::with_capacity(rows.len());
    for (at, row) in rows.into_iter().enumerate() {
        let row = row.strip_suffix('\r').unwrap_or(row);
        let number = number_at(at);
        let was_open = state.open.is_some();
        let fenced = state.row(row, bounded);
        // A fence that this row opened starts here.
        if !was_open && let Some(open) = state.open.as_mut() {
            open.started.line = number;
        }
        lines.push(Line {
            number,
            text: row,
            fenced,
        });
    }
    state.unclosed.extend(state.open.map(|open| open.started));
    Scanned {
        lines,
        unclosed: state.unclosed,
    }
}

/// The lines that are not fenced.
pub(super) fn unfenced<'a, 'b>(lines: &'b [Line<'a>]) -> impl Iterator<Item = &'b Line<'a>> + 'b {
    lines.iter().filter(|line| !line.fenced)
}

#[cfg(test)]
mod tests {
    use super::{Bounded, lines, scan};

    #[test]
    fn lines_are_counted_from_one_and_a_carriage_return_before_the_line_feed_is_dropped() {
        let found = lines("a\r\nb\n\nc");
        let texts: Vec<_> = found
            .iter()
            .map(|line| (line.number.get(), line.text))
            .collect();
        assert_eq!(texts, [(1, "a"), (2, "b"), (3, ""), (4, "c")]);
    }

    #[test]
    fn a_fence_ends_at_a_line_with_at_least_as_many_of_the_same_character() {
        let found = lines("````\nx\n```\n~~~~\ny\n````\nz\n   ```\nw\n```");
        let fenced: Vec<_> = found.iter().map(|line| line.fenced).collect();
        assert_eq!(
            fenced,
            [true, true, true, true, true, true, false, true, true, true]
        );
    }

    #[test]
    fn an_unclosed_fence_runs_to_the_end_of_the_file() {
        let found = lines("a\n```\nb\nc");
        assert_eq!(
            found.iter().map(|line| line.fenced).collect::<Vec<_>>(),
            [false, true, true, true]
        );
    }

    fn unclosed(text: &str, bounded: Bounded) -> Vec<(u32, bool)> {
        scan(text, Some(bounded))
            .unclosed
            .iter()
            .map(|open| (open.line.get(), open.in_element_place))
            .collect()
    }

    #[test]
    fn a_fence_outside_an_element_place_runs_to_the_end_of_the_file_and_is_unclosed_there() {
        let text = "## Notes\n```\n## Architecture ADDED\n### ARC-ORD-001 x\n";
        let found = scan(text, Some(Bounded::DesignSections));
        assert_eq!(
            found
                .lines
                .iter()
                .map(|line| line.fenced)
                .collect::<Vec<_>>(),
            [false, true, true, true]
        );
        assert_eq!(unclosed(text, Bounded::DesignSections), [(2, false)]);
    }

    #[test]
    fn a_fence_in_an_element_place_ends_unclosed_before_a_line_that_would_be_a_heading_of_level_one_to_three()
     {
        let text = "## Architecture ADDED\n### ARC-ORD-001 x\n```\ncode\n#### four\n### ARC-ORD-002 y\ntext\n";
        let found = scan(text, Some(Bounded::DesignSections));
        assert_eq!(
            found
                .lines
                .iter()
                .map(|line| line.fenced)
                .collect::<Vec<_>>(),
            [false, false, true, true, true, false, false]
        );
        assert_eq!(unclosed(text, Bounded::DesignSections), [(3, true)]);
        // The line that ended it is read as a heading outside any fence, and the next fence line
        // opens another.
        let again = "## Elements\n### ARC-ORD-001 x\n```\n## Notes\n```\n";
        assert_eq!(
            unclosed(again, Bounded::ElementsSection),
            [(3, true), (5, false)]
        );
    }

    #[test]
    fn a_fence_in_an_element_place_that_closes_in_time_is_closed_and_other_headings_are_not_elements_places()
     {
        let text = "## Elements\n### ARC-ORD-001 x\n```\n#### deep\n```\n## Notes\n```\nx\n";
        assert_eq!(unclosed(text, Bounded::ElementsSection), [(7, false)]);
        // The two kinds of place are not each other's.
        assert_eq!(
            unclosed("## Elements\n```\n### x\n", Bounded::DesignSections),
            [(2, false)]
        );
        assert_eq!(
            unclosed(
                "## Architecture ADDED\n```\n### x\n",
                Bounded::ElementsSection
            ),
            [(2, false)]
        );
    }

    #[test]
    fn a_scan_without_a_bound_is_the_plain_lines() {
        let text = "## Architecture ADDED\n```\n### x\n```\ny\n";
        assert_eq!(scan(text, None).lines, lines(text));
    }

    #[test]
    fn four_spaces_do_not_open_a_fence() {
        assert!(lines("    ```\nx").iter().all(|line| !line.fenced));
    }
}
