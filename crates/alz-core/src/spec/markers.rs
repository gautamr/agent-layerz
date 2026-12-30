//! The clarification marker (spec §9.6 "The clarification marker"):
//! `[NEEDS CLARIFICATION: <question>; <register id>]`.

use std::num::NonZeroU32;

use crate::spec::lines::Line;
use crate::spec::names::RegisterId;

const KEYWORD: &str = "NEEDS CLARIFICATION";

/// How many bytes of `after`, the text that follows the keyword, a well-formed marker takes up to
/// and including its `]`: `: `, a question that is not only white space, `; `, a register id and
/// the first `]`. `None` when the marker is not well formed.
fn well_formed_length(after: &str) -> Option<usize> {
    let body = after.strip_prefix(": ")?;
    let (inside, _) = body.split_once(']')?;
    let (question, register) = inside.rsplit_once("; ")?;
    (!question.trim().is_empty() && RegisterId::try_from(register).is_ok()).then(|| {
        after
            .len()
            .saturating_sub(body.len())
            .saturating_add(inside.len())
            .saturating_add(1)
    })
}

/// The markers of a file by the line they stand on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Markers {
    /// The lines of the markers that are not well formed, one entry for each marker.
    pub malformed: Vec<NonZeroU32>,
    /// The lines of the open markers, one entry for each.
    pub open: Vec<NonZeroU32>,
}

/// Every occurrence of the keyword in `lines`, fenced code included.
pub(super) fn scan(lines: &[Line<'_>]) -> Markers {
    lines.iter().fold(Markers::default(), |found, line| {
        line.text
            .match_indices(KEYWORD)
            .fold(found, |mut found, (at, _)| {
                let bracketed = line
                    .text
                    .get(..at)
                    .is_some_and(|before| before.ends_with('['));
                let after = line
                    .text
                    .get(at.saturating_add(KEYWORD.len())..)
                    .unwrap_or_default();
                if bracketed && well_formed_length(after).is_some() {
                    found.open.push(line.number);
                } else {
                    found.malformed.push(line.number);
                }
                found
            })
    })
}

/// Whether the cell is exactly one well-formed marker.
pub(super) fn is_marker_cell(cell: &str) -> bool {
    cell.strip_prefix('[')
        .and_then(|rest| rest.strip_prefix(KEYWORD))
        .and_then(|after| well_formed_length(after).map(|length| (after, length)))
        .is_some_and(|(after, length)| length == after.len())
}

#[cfg(test)]
mod tests {
    use super::{is_marker_cell, scan};
    use crate::spec::lines::lines;

    fn counts(text: &str) -> (usize, usize) {
        let found = scan(&lines(text));
        (found.open.len(), found.malformed.len())
    }

    #[test]
    fn a_marker_with_a_question_and_a_register_id_is_open() {
        assert_eq!(
            counts("- [NEEDS CLARIFICATION: who approves?; Q-12]"),
            (1, 0)
        );
        assert_eq!(counts("[NEEDS CLARIFICATION: a; b; Q-12/x#1]"), (1, 0));
    }

    #[test]
    fn a_marker_without_a_register_id_a_question_or_a_closing_bracket_is_malformed() {
        assert_eq!(counts("[NEEDS CLARIFICATION: who approves?]"), (0, 1));
        assert_eq!(counts("[NEEDS CLARIFICATION: ; Q-1]"), (0, 1));
        assert_eq!(counts("[NEEDS CLARIFICATION: who?;\nQ-1]"), (0, 1));
        assert_eq!(counts("NEEDS CLARIFICATION: who?; Q-1"), (0, 1));
        assert_eq!(counts("[NEEDS CLARIFICATION: who?; Q 1]"), (0, 1));
        assert_eq!(counts("[needs clarification: who?; Q-1]"), (0, 0));
    }

    #[test]
    fn a_marker_in_a_fenced_block_counts() {
        assert_eq!(counts("```\n[NEEDS CLARIFICATION: who?; Q-1]\n```"), (1, 0));
    }

    #[test]
    fn a_cell_is_a_marker_only_when_it_is_exactly_one() {
        assert!(is_marker_cell("[NEEDS CLARIFICATION: who?; Q-1]"));
        assert!(!is_marker_cell("[NEEDS CLARIFICATION: who?; Q-1] and more"));
        assert!(!is_marker_cell("REQ-ORD-001"));
    }
}
