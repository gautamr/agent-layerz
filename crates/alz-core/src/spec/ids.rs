//! Where an id is read (spec §9.6 "Requirement ids"): a text that starts with `REQ-` and breaks the
//! grammar is told apart from a text that is no id at all.

use crate::spec::names::ReqId;

/// What a text is where an id belongs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum IdText {
    /// An id.
    Id(ReqId),
    /// A text that starts with `REQ-` and breaks the id grammar.
    Broken,
    /// Any other text.
    NotAnId,
}

/// Reads `text`, which holds the whole of one id.
pub(super) fn read_id(text: &str) -> IdText {
    ReqId::try_from(text).map_or_else(
        |_| {
            if text.starts_with("REQ-") {
                IdText::Broken
            } else {
                IdText::NotAnId
            }
        },
        IdText::Id,
    )
}

#[cfg(test)]
mod tests {
    use super::{IdText, read_id};

    fn is_id(text: &str) -> bool {
        matches!(read_id(text), IdText::Id(_))
    }

    #[test]
    fn each_number_has_one_spelling() {
        assert!(is_id("REQ-ORD-001"));
        assert!(is_id("REQ-ORD-999"));
        assert!(is_id("REQ-ORD-1000"));
        assert!(is_id("REQ-PAY2-123456789"));
        assert!(!is_id("REQ-ORD-000"));
        assert!(!is_id("REQ-ORD-01"));
        assert!(!is_id("REQ-ORD-0999"));
        assert!(!is_id("REQ-ORD-1234567890"));
        assert!(!is_id("REQ-ORD-"));
    }

    #[test]
    fn the_prefix_is_two_to_ten_upper_case_letters_or_digits_starting_with_a_letter() {
        assert!(!is_id("REQ-O-001"));
        assert!(!is_id("REQ-ORDERSAHEAD-001"));
        assert!(!is_id("REQ-2RD-001"));
        assert!(!is_id("REQ-ord-001"));
        assert!(!is_id("req-ORD-001"));
    }

    #[test]
    fn a_text_that_starts_with_req_and_breaks_the_grammar_is_told_apart() {
        assert_eq!(read_id("REQ-ORD-4"), IdText::Broken);
        assert_eq!(read_id("ORD-004"), IdText::NotAnId);
    }
}
