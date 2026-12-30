//! The clarification marker (spec §9.6 "The clarification marker"):
//! `[NEEDS CLARIFICATION: <question>; <register id>]`.

use std::num::NonZeroU32;

use crate::spec::lines::Line;
use crate::spec::markdown::Forward;
use crate::spec::names::RegisterId;

const KEYWORD: &str = "NEEDS CLARIFICATION";

/// The longest register id in bytes: 64 characters of at most four bytes each. A longer text is
/// refused without being read.
const REGISTER_BYTES: usize = 256;

fn is_close(c: char) -> bool {
    c == ']'
}

fn is_content(c: char) -> bool {
    !c.is_whitespace()
}

/// The searches that decide whether markers of one line are well formed. Markers are asked about
/// from left to right, so each search starts where the last one ended and no part of the line is
/// read twice: a line of many openers takes time in proportion to its length.
struct Searches<'t> {
    text: &'t str,
    /// Where each `; ` of the line is.
    semicolons: Vec<usize>,
    close: Forward<fn(char) -> bool>,
    content: Forward<fn(char) -> bool>,
}

impl<'t> Searches<'t> {
    fn new(text: &'t str) -> Self {
        Self {
            text,
            semicolons: text.match_indices("; ").map(|(at, _)| at).collect(),
            close: Forward::new(is_close),
            content: Forward::new(is_content),
        }
    }

    /// Where a well-formed marker ends, just after its `]`, when the text from `after` (the end
    /// of the keyword) is `: `, a question that is not only white space, `; `, a register id and
    /// the first `]`. `None` when the marker is not well formed.
    fn well_formed_end(&mut self, after: usize) -> Option<usize> {
        let body = after.checked_add(2)?;
        self.text.get(after..body).filter(|colon| *colon == ": ")?;
        let close = self.close.at_or_after(self.text, body)?;
        let before = self
            .semicolons
            .partition_point(|at| at.saturating_add(2) <= close);
        let semicolon = self
            .semicolons
            .get(before.checked_sub(1)?)
            .copied()
            .filter(|at| *at >= body)?;
        let question_has_text = self
            .content
            .at_or_after(self.text, body)
            .is_some_and(|at| at < semicolon);
        let register = self.text.get(semicolon.saturating_add(2)..close)?;
        (question_has_text
            && register.len() <= REGISTER_BYTES
            && RegisterId::try_from(register).is_ok())
        .then(|| close.saturating_add(1))
    }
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
        if !line.text.contains(KEYWORD) {
            return found;
        }
        let mut searches = Searches::new(line.text);
        line.text
            .match_indices(KEYWORD)
            .fold(found, |mut found, (at, _)| {
                let bracketed = line
                    .text
                    .get(..at)
                    .is_some_and(|before| before.ends_with('['));
                let after = at.saturating_add(KEYWORD.len());
                if bracketed && searches.well_formed_end(after).is_some() {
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
        .is_some_and(|_| {
            Searches::new(cell).well_formed_end(KEYWORD.len().saturating_add(1)) == Some(cell.len())
        })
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
