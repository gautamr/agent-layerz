//! An `Addresses:` line (spec §9.6 "Design"): a line outside fenced code that starts with
//! `Addresses:`, and the requirement ids it lists. Only these lines cite requirements. A line is
//! read in time linear in its length: it is split at commas, and each item is checked against the
//! id grammar, with no pattern built from its text.

use std::num::NonZeroU32;

use crate::diagnostic::Message;
use crate::spec::finding::Problem;
use crate::spec::ids::{IdText, read_id};
use crate::spec::lines::Line;
use crate::spec::model::Citation;
use crate::spec::names::ReqId;
use crate::spec::rule::Rule;

const LABEL: &str = "Addresses:";

/// The text after the label of an `Addresses:` line, when `line` is one.
pub(super) fn addresses<'a>(line: &Line<'a>) -> Option<&'a str> {
    if line.fenced {
        None
    } else {
        line.text.strip_prefix(LABEL)
    }
}

/// What an `Addresses:` line lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Listed {
    /// No text after the label.
    Empty,
    /// The ids it lists, in order, and whether a position was not an id.
    Cited { ids: Vec<ReqId>, broken: bool },
}

/// Reads the text after the label: ids separated by commas.
pub(super) fn listed(text: &str) -> Listed {
    if text.trim().is_empty() {
        return Listed::Empty;
    }
    let (ids, broken) =
        text.split(',')
            .map(str::trim)
            .fold(
                (Vec::new(), false),
                |(mut ids, broken), item| match read_id(item) {
                    IdText::Id(id) => {
                        ids.push(id);
                        (ids, broken)
                    }
                    IdText::Broken | IdText::NotAnId => (ids, true),
                },
            );
    Listed::Cited { ids, broken }
}

/// The citation of an `Addresses:` line, with the SPEC110 problem when a position is not an id, or
/// `empty` as the problem when the line lists nothing (its rule depends on where the line stands).
pub(super) fn read(
    number: NonZeroU32,
    text: &str,
    empty: impl FnOnce() -> Problem,
) -> (Option<Citation>, Option<Problem>) {
    match listed(text) {
        Listed::Empty => (None, Some(empty())),
        Listed::Cited { ids, broken } => (
            Some(Citation { line: number, ids }),
            broken.then(|| {
                Problem::at(
                    number,
                    Rule::IdGrammar,
                    Message::new("not a requirement id; an id is REQ-<PREFIX>-<number>"),
                )
            }),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::{Listed, listed};

    #[test]
    fn a_list_is_ids_separated_by_commas_and_a_position_that_is_not_an_id_is_noted() {
        assert!(matches!(
            listed(" REQ-ORD-001, REQ-ORD-002 "),
            Listed::Cited { ids, broken: false } if ids.len() == 2
        ));
        assert!(matches!(
            listed("REQ-ORD-001, , x"),
            Listed::Cited { ids, broken: true } if ids.len() == 1
        ));
        assert_eq!(listed("  \t"), Listed::Empty);
        assert_eq!(listed(""), Listed::Empty);
    }
}
