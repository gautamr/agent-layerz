//! Headings, tables and links as alz reads them (spec §9.6 "Markdown as alz reads it", "Links").
//! Every function reads a line in time linear in its length; no pattern is built from the text.

use std::num::NonZeroU32;
use std::ops::Range;

use crate::spec::lines::Line;

/// An ATX heading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Heading<'a> {
    pub level: u8,
    pub text: &'a str,
}

/// The heading that a line is: up to three spaces, one to six `#`, a space and the text, without a
/// closing `#` run and trailing white space.
pub(super) fn heading(text: &str) -> Option<Heading<'_>> {
    let trimmed = text.trim_start_matches(' ');
    let indent = text.len().saturating_sub(trimmed.len());
    let hashes = trimmed.bytes().take_while(|byte| *byte == b'#').count();
    let rest = trimmed.get(hashes..)?.strip_prefix(' ')?;
    let level = u8::try_from(hashes)
        .ok()
        .filter(|level| (1..=6).contains(level))?;
    let body = rest.trim_end();
    let stripped = body.trim_end_matches('#');
    let text = if stripped.is_empty() {
        ""
    } else if stripped.len() < body.len() && stripped.ends_with(char::is_whitespace) {
        stripped.trim_end()
    } else {
        body
    };
    (indent <= 3).then_some(Heading {
        level,
        text: text.trim(),
    })
}

/// The cells of a table line: split at each `|` that does not follow a `\`, the empty cell
/// before the first `|` and the one after the last dropped, each trimmed.
pub(super) fn cells(text: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut start = 0;
    let mut previous = None;
    for (at, found) in text.char_indices() {
        if found == '|' && previous != Some('\\') {
            parts.push(text.get(start..at).unwrap_or_default());
            start = at.saturating_add(1);
        }
        previous = Some(found);
    }
    parts.push(text.get(start..).unwrap_or_default());
    let without_first = match parts.split_first() {
        Some((first, rest)) if first.trim().is_empty() => rest.to_vec(),
        Some(_) | None => parts,
    };
    let without_last = match without_first.split_last() {
        Some((last, rest)) if last.trim().is_empty() && !rest.is_empty() => rest.to_vec(),
        Some(_) | None => without_first,
    };
    without_last.into_iter().map(str::trim).collect()
}

/// Whether a line is a table line: after up to three spaces it starts with `|`.
pub(super) fn is_table_line(text: &str) -> bool {
    let trimmed = text.trim_start_matches(' ');
    text.len().saturating_sub(trimmed.len()) <= 3 && trimmed.starts_with('|')
}

/// A table: its header, and its rows after the delimiter row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Table<'a> {
    pub header_line: NonZeroU32,
    pub header: Vec<&'a str>,
    pub rows: Vec<(NonZeroU32, Vec<&'a str>)>,
}

/// The tables among `lines`: each a run of consecutive unfenced table lines. Its first line is the
/// header, its second the delimiter row, and the rest its rows.
pub(super) fn tables<'a>(lines: &[Line<'a>]) -> Vec<Table<'a>> {
    let mut found = Vec::new();
    let mut run: Vec<&Line<'a>> = Vec::new();
    for line in lines.iter().chain(std::iter::once(&END)) {
        if !line.fenced && is_table_line(line.text) {
            run.push(line);
        } else {
            if let Some((header, rest)) = run.split_first() {
                found.push(Table {
                    header_line: header.number,
                    header: cells(header.text),
                    rows: rest
                        .iter()
                        .skip(1)
                        .map(|row| (row.number, cells(row.text)))
                        .collect(),
                });
            }
            run.clear();
        }
    }
    found
}

/// A line that ends every table, so the last run is closed.
const END: Line<'static> = Line {
    number: NonZeroU32::MIN,
    text: "",
    fenced: false,
};

/// The first table among `lines`.
pub(super) fn first_table<'a>(lines: &[Line<'a>]) -> Option<Table<'a>> {
    tables(lines).into_iter().next()
}

/// Whether `target` starts with a scheme: ASCII letters, digits, `+`, `-` or `.`, then `:`.
fn has_scheme(target: &str) -> bool {
    target.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.is_empty()
            && scheme
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'-' | b'.'))
    })
}

/// The targets of the inline links `[text](target)` of a line that are checked: those that start
/// neither with a scheme nor with `#`. An image's target counts as a link's. The target is
/// `<...>` or the text up to the first white space or `)`, and a `)` must follow. The targets
/// are disjoint: a `](` that starts inside the target of the link before it (or before the `>` that
/// ends it) is part of that target and is no link of its own, so the targets together are no longer
/// than the line.
///
/// One pass from left to right: the first `[`, the last `)` and the next stop after each match are
/// kept, and a search for a stop starts where the last one ended, so the work is linear in the length
/// of the line.
pub(super) fn link_targets(text: &str) -> Vec<&str> {
    link_target_spans(text)
        .into_iter()
        .filter_map(|span| text.get(span))
        .collect()
}

/// The byte ranges of the targets that [`link_targets`] returns, in order: what `alz spec archive`
/// rewrites (spec §9.6 "Archive" 5). The range of a `<...>` target lies inside the angle
/// brackets. The work is linear in the length of the line, as it is for [`link_targets`].
pub(super) fn link_target_spans(text: &str) -> Vec<Range<usize>> {
    let first_open = text.find('[');
    let last_close = text.rfind(')');
    let mut angle = Forward::new(|c| c == '>');
    let mut stop = Forward::new(|c| c.is_whitespace() || c == ')');
    let mut consumed = 0_usize;
    text.match_indices("](")
        .filter(|(at, _)| first_open.is_some_and(|open| open < *at))
        .filter_map(|(at, found)| {
            if at < consumed {
                return None;
            }
            let from = at.saturating_add(found.len());
            let (span, rest_from) = if text.get(from..)?.starts_with('<') {
                let start = from.saturating_add(1);
                let end = angle.at_or_after(text, start)?;
                (start..end, end.saturating_add(1))
            } else {
                let end = stop.at_or_after(text, from).unwrap_or(text.len());
                (from..end, end)
            };
            let target = text.get(span.clone())?;
            let closed = last_close.is_some_and(|close| close >= rest_from);
            if closed {
                consumed = rest_from;
            }
            (closed && !target.starts_with('#') && !has_scheme(target)).then_some(span)
        })
        .collect()
}

/// A search for the next character that satisfies a test, from positions that only grow: a result
/// still ahead of the position is reused, so no part of the text is searched twice.
pub(super) struct Forward<F> {
    found: Option<usize>,
    exhausted: bool,
    test: F,
}

impl<F: Fn(char) -> bool> Forward<F> {
    pub(super) const fn new(test: F) -> Self {
        Self {
            found: None,
            exhausted: false,
            test,
        }
    }

    pub(super) fn at_or_after(&mut self, text: &str, from: usize) -> Option<usize> {
        if let Some(found) = self.found.filter(|found| *found >= from) {
            return Some(found);
        }
        if self.exhausted {
            return None;
        }
        let found = text
            .get(from..)
            .and_then(|rest| rest.find(|c| (self.test)(c)))
            .map(|at| from.saturating_add(at));
        self.exhausted = found.is_none();
        self.found = found;
        found
    }
}

#[cfg(test)]
mod tests {
    use super::{cells, heading, link_target_spans, link_targets};

    #[test]
    fn a_heading_is_up_to_three_spaces_one_to_six_hashes_a_space_and_its_text() {
        let found = heading("  ## Requirements  ");
        assert_eq!(found.map(|h| (h.level, h.text)), Some((2, "Requirements")));
        assert!(heading("    ## no").is_none());
        assert!(heading("####### seven").is_none());
        assert!(heading("##nospace").is_none());
        assert!(heading("##").is_none());
    }

    #[test]
    fn a_closing_run_of_hashes_is_not_part_of_the_heading_text() {
        assert_eq!(
            heading("### REQ-ORD-001 Total ###").map(|h| h.text),
            Some("REQ-ORD-001 Total")
        );
        assert_eq!(heading("## C#").map(|h| h.text), Some("C#"));
    }

    #[test]
    fn cells_split_at_a_pipe_that_does_not_follow_a_backslash_and_drop_the_outer_empty_ones() {
        assert_eq!(cells("| a | b\\|c | |"), ["a", "b\\|c", ""]);
        assert_eq!(cells("| a | b"), ["a", "b"]);
        assert_eq!(cells("  | a |  "), ["a"]);
    }

    #[test]
    fn overlapping_openers_make_one_target_and_not_one_for_each_opener() {
        assert_eq!(link_targets("[](a/](a/)"), ["a/](a/"]);
        assert_eq!(link_targets("[](<a/](<a/>)"), ["a/](<a/"]);
        // After the first target ends, the next opener is a link of its own.
        assert_eq!(link_targets("[](a/) [](b/)"), ["a/", "b/"]);
        assert_eq!(link_targets("[](<a/>)[](<b/>)"), ["a/", "b/"]);
        // Target lengths add up to no more than the line.
        let line = format!("[{}{}", "](a/".repeat(5_000), ")");
        let total: usize = link_targets(&line).iter().map(|target| target.len()).sum();
        assert!(total <= line.len(), "{total}");
    }

    /// Spec §9.6 "Archive" 5: the ranges are the targets, inside the angle brackets of a `<...>` one.
    #[test]
    fn the_spans_are_the_byte_ranges_of_the_targets() {
        let line = "[a](x.md) é [b](<y z.md>) [c](#top) [d](../e/ \"t\")";
        let found: Vec<&str> = link_target_spans(line)
            .into_iter()
            .filter_map(|span| line.get(span))
            .collect();
        assert_eq!(found, ["x.md", "y z.md", "../e/"]);
        assert_eq!(found, link_targets(line));
    }

    #[test]
    fn only_a_relative_target_is_a_link_to_check() {
        let found = link_targets(
            "[a](x.md) [b](https://x.test/y) [c](#top) ![d](<img one.png>) [e](mailto:a@b.test) [f](../g.md#h \"t\") [g](broken",
        );
        assert_eq!(found, ["x.md", "img one.png", "../g.md#h"]);
    }
}
