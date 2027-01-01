//! DOC102, DOC103 and DOC104: the rules that read a doc as lines (spec §9.5 "Lines").
//!
//! Every rule reads a line in time linear in its length, and no regular expression is built from
//! repository text. A finding names a line and never prints it.

use std::num::NonZeroU32;

use crate::docs_check::front_matter::{Block, block};
use crate::stack::docs::HistoryTemplate;

/// The phrases that start a line that narrates a move or a review, compared ignoring ASCII case.
const NARRATION: [&str; 8] = [
    "moved by",
    "moved from",
    "moved to",
    "moved on",
    "moved here",
    "reviewed by",
    "approved by",
    "signed off by",
];

/// The headings that open a changelog or history section, once normalised.
const HISTORY_HEADINGS: [&str; 9] = [
    "changelog",
    "change log",
    "change history",
    "changes",
    "history",
    "revision history",
    "revisions",
    "version history",
    "document history",
];

/// What a line breaks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Breach {
    /// DOC102, with the position in `docs.history_ids` of the template that matched.
    TaskId(usize),
    /// DOC103.
    Narration,
    /// DOC104.
    HistoryHeading,
}

/// A line that breaks a rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Found {
    pub line: NonZeroU32,
    pub breach: Breach,
}

/// Which rules read the doc: DOC104 does not read `CHANGELOG.md` in the root.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reads {
    All,
    ExceptHeadings,
}

/// The lines of `text` as the rules count them: split at a line feed, a carriage return before it
/// dropped, and a leading byte order mark left out.
pub(super) fn lines_of(text: &str) -> Vec<&str> {
    text.strip_prefix('\u{feff}')
        .unwrap_or(text)
        .split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

/// The lines of a doc that break DOC102, DOC103 or DOC104, in line order. A leading front matter
/// block that is closed and every fenced code block are not read; a fence is looked for only after
/// the front matter, so one opened inside it (a YAML block scalar) hides nothing of the body.
pub(super) fn breaches(lines: &[&str], templates: &[HistoryTemplate], reads: Reads) -> Vec<Found> {
    let skipped = match block(lines) {
        Block::Closed { lines } => lines,
        Block::Absent | Block::Unclosed => 0,
    };
    lines
        .iter()
        .enumerate()
        .skip(skipped)
        .scan(None::<Fence>, |open, (index, line)| {
            let (next, in_code) = step(*open, line);
            *open = next;
            Some((!in_code).then_some((index, *line)))
        })
        .flatten()
        .filter_map(|(index, line)| {
            let number = u32::try_from(index.saturating_add(1)).ok()?;
            breach_of(line, templates, reads).map(|breach| Found {
                line: NonZeroU32::new(number).unwrap_or(NonZeroU32::MIN),
                breach,
            })
        })
        .collect()
}

fn breach_of(line: &str, templates: &[HistoryTemplate], reads: Reads) -> Option<Breach> {
    names_a_task(line, templates)
        .map(Breach::TaskId)
        .or_else(|| narrates(line).then_some(Breach::Narration))
        .or_else(|| (reads == Reads::All && opens_history(line)).then_some(Breach::HistoryHeading))
}

// ---- fenced code ----

/// An open fence: its character and how many of them opened it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Fence {
    mark: u8,
    length: usize,
}

/// The fence a line starts, after up to three spaces, with three or more backticks or tildes.
fn fence_of(line: &str) -> Option<Fence> {
    let bytes = line.as_bytes();
    let spaces = bytes.iter().take_while(|byte| **byte == b' ').count();
    let rest = bytes.get(spaces..).filter(|_| spaces <= 3)?;
    let mark = rest.first().copied().filter(|m| matches!(m, b'`' | b'~'))?;
    let length = rest.iter().take_while(|byte| **byte == mark).count();
    (length >= 3).then_some(Fence { mark, length })
}

/// The state after `line` and whether the line belongs to a fenced block, its fences included.
fn step(open: Option<Fence>, line: &str) -> (Option<Fence>, bool) {
    match (open, fence_of(line)) {
        (None, None) => (None, false),
        (None, Some(fence)) => (Some(fence), true),
        (Some(open), Some(fence)) if fence.mark == open.mark && fence.length >= open.length => {
            (None, true)
        }
        (Some(open), Some(_) | None) => (Some(open), true),
    }
}

// ---- DOC102 ----

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The position of the first template, in order, that the line names a task by: the prefix, then
/// one or more ASCII digits, with no ASCII letter, digit or `_` before the prefix or after the
/// digits. Prefix and line are compared ignoring ASCII case.
fn names_a_task(line: &str, templates: &[HistoryTemplate]) -> Option<usize> {
    let bytes = line.as_bytes();
    let ends = digit_run_ends(bytes);
    templates.iter().position(|template| {
        let prefix = template.prefix().as_bytes();
        !prefix.is_empty()
            && bytes.windows(prefix.len()).enumerate().any(|(at, window)| {
                window.eq_ignore_ascii_case(prefix) && bounded(bytes, &ends, at, prefix.len())
            })
    })
}

/// For each position, where the run of ASCII digits that starts there ends (the position itself
/// when no digit is there), in reverse order, so that position `i` is at `len - 1 - i`.
fn digit_run_ends(bytes: &[u8]) -> Vec<usize> {
    bytes
        .iter()
        .enumerate()
        .rev()
        .fold(
            (Vec::new(), bytes.len()),
            |(mut ends, later), (at, byte)| {
                let end = if byte.is_ascii_digit() { later } else { at };
                ends.push(end);
                (ends, end)
            },
        )
        .0
}

/// Whether the prefix at `at` is followed by digits and is not part of a longer word.
fn bounded(bytes: &[u8], ends: &[usize], at: usize, prefix_length: usize) -> bool {
    let after_prefix = at.saturating_add(prefix_length);
    let end = bytes
        .len()
        .checked_sub(1)
        .and_then(|last| last.checked_sub(after_prefix))
        .and_then(|reversed| ends.get(reversed))
        .copied()
        .unwrap_or(after_prefix);
    let before_is_word = at
        .checked_sub(1)
        .and_then(|before| bytes.get(before))
        .is_some_and(|byte| is_word(*byte));
    let after_is_word = bytes.get(end).is_some_and(|byte| is_word(*byte));
    end > after_prefix && !before_is_word && !after_is_word
}

// ---- DOC103 ----

/// The line without its leading white space, block quote marks, list markers and emphasis marks.
fn without_markers(line: &str) -> &str {
    std::iter::successors(Some(trim_markers(line)), |trimmed| {
        after_number_marker(trimmed).map(trim_markers)
    })
    .last()
    .unwrap_or(line)
}

fn trim_markers(text: &str) -> &str {
    text.trim_start_matches(|character: char| {
        character.is_whitespace() || matches!(character, '>' | '*' | '_' | '-' | '+')
    })
}

/// What follows a list number such as `1.` or `2)`, when the text starts with one.
fn after_number_marker(text: &str) -> Option<&str> {
    let after_digits = text.trim_start_matches(|character: char| character.is_ascii_digit());
    after_digits
        .strip_prefix(['.', ')'])
        .filter(|_| after_digits.len() < text.len())
}

/// Whether the line starts, once its markers are removed, with a phrase of narration followed by a
/// space, a colon or the end of the line.
fn narrates(line: &str) -> bool {
    let rest = without_markers(line).as_bytes();
    NARRATION.iter().any(|phrase| {
        let phrase = phrase.as_bytes();
        rest.get(..phrase.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(phrase))
            && rest
                .get(phrase.len())
                .is_none_or(|next| matches!(next, b' ' | b':'))
    })
}

// ---- DOC104 ----

/// Whether the line is an ATX heading whose text opens a changelog or history section.
fn opens_history(line: &str) -> bool {
    let bytes = line.as_bytes();
    let spaces = bytes.iter().take_while(|byte| **byte == b' ').count();
    let Some(rest) = line.get(spaces..).filter(|_| spaces <= 3) else {
        return false;
    };
    let hashes = rest.bytes().take_while(|byte| *byte == b'#').count();
    rest.get(hashes..)
        .filter(|_| (1..=6).contains(&hashes))
        .filter(|text| text.is_empty() || text.starts_with(' '))
        .is_some_and(|text| {
            let words = without_closing_hashes(text)
                .trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '_'))
                .trim_end_matches(|c: char| c.is_whitespace() || matches!(c, '*' | '_' | ':'))
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .to_ascii_lowercase();
            HISTORY_HEADINGS.contains(&words.as_str())
        })
}

/// The text of an ATX heading without its closing sequence of `#`, which `CommonMark` takes only
/// after a space (or when it is all the text): `## History ##` is `History`, `## History#` is not.
fn without_closing_hashes(text: &str) -> &str {
    let body = text.trim_end();
    let kept = body.trim_end_matches('#');
    if kept.is_empty() || kept.ends_with(char::is_whitespace) {
        kept
    } else {
        body
    }
}

#[cfg(test)]
mod tests;
