//! A file as lines (spec §9.6 "Markdown as alz reads it"): a line ends at a line feed, a carriage
//! return before it is dropped, and lines are counted from 1. Each line knows whether it lies in
//! a fenced code block, which every rule except the marker rule skips.

use std::num::NonZeroU32;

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

/// The lines of `text`, with the fenced ones marked.
pub(super) fn lines(text: &str) -> Vec<Line<'_>> {
    let mut rows: Vec<&str> = text.split('\n').collect();
    if rows.last().is_some_and(|last| last.is_empty()) {
        rows.pop();
    }
    rows.into_iter()
        .enumerate()
        .scan(None::<Fence>, |open, (at, row)| {
            let row = row.strip_suffix('\r').unwrap_or(row);
            let seen = fence_of(row);
            let fenced = match (*open, seen) {
                (None, None) => false,
                (None, Some(fence)) => {
                    *open = Some(fence);
                    true
                }
                (Some(fence), Some(closing))
                    if closing.mark == fence.mark && closing.length >= fence.length =>
                {
                    *open = None;
                    true
                }
                (Some(_), _) => true,
            };
            Some(Line {
                number: number_at(at),
                text: row,
                fenced,
            })
        })
        .collect()
}

/// The lines that are not fenced.
pub(super) fn unfenced<'a, 'b>(lines: &'b [Line<'a>]) -> impl Iterator<Item = &'b Line<'a>> + 'b {
    lines.iter().filter(|line| !line.fenced)
}

#[cfg(test)]
mod tests {
    use super::lines;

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

    #[test]
    fn four_spaces_do_not_open_a_fence() {
        assert!(lines("    ```\nx").iter().all(|line| !line.fenced));
    }
}
