//! Where an id is read (spec §9.6 "Requirement ids", "Elements"): a text that starts with `REQ-` (or
//! `ARC-`) and breaks the grammar is told apart from a text that is no id at all.

use crate::spec::names::{ElementId, ReqId};

/// What a text is where an id belongs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum IdText<I = ReqId> {
    /// An id.
    Id(I),
    /// A text that starts with the id's tag and breaks the id grammar.
    Broken,
    /// Any other text.
    NotAnId,
}

/// Reads `text` with `parse`, which holds the whole of one id of the kind that starts with `tag`.
fn read_tagged<I>(text: &str, tag: &str, parse: impl FnOnce(&str) -> Option<I>) -> IdText<I> {
    parse(text).map_or_else(
        || {
            if text.starts_with(tag) {
                IdText::Broken
            } else {
                IdText::NotAnId
            }
        },
        IdText::Id,
    )
}

/// Reads `text`, which holds the whole of one requirement id.
pub(super) fn read_id(text: &str) -> IdText {
    read_tagged(text, "REQ-", |text| ReqId::try_from(text).ok())
}

/// Reads `text`, which holds the whole of one element id.
pub(super) fn read_element_id(text: &str) -> IdText<ElementId> {
    read_tagged(text, "ARC-", |text| ElementId::try_from(text).ok())
}

#[cfg(test)]
mod tests {
    use super::{IdText, read_element_id, read_id};

    fn is_id(text: &str) -> bool {
        matches!(read_id(text), IdText::Id(_))
    }

    fn is_element(text: &str) -> bool {
        matches!(read_element_id(text), IdText::Id(_))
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

    #[test]
    fn an_element_id_spells_its_prefix_and_number_as_a_requirement_id_does() {
        assert!(is_element("ARC-ORD-001"));
        assert!(is_element("ARC-PAY2-1000"));
        assert!(!is_element("ARC-ORD-01"));
        assert!(!is_element("ARC-ORD-000"));
        assert!(!is_element("ARC-O-001"));
        assert!(!is_element("ARC-ord-001"));
        assert!(!is_element("arc-ORD-001"));
        // The two kinds are not each other.
        assert!(!is_element("REQ-ORD-001"));
        assert!(!is_id("ARC-ORD-001"));
        assert_eq!(read_element_id("ARC-ORD-4"), IdText::Broken);
        assert_eq!(read_element_id("REQ-ORD-001"), IdText::NotAnId);
    }
}
