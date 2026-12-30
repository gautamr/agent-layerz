//! The EARS shapes and the unmeasurable words (spec §9.6 "EARS"). alz checks form, not meaning:
//! whether the subject is the system, whether the response asks for one behaviour and whether a
//! value is concrete are for the spec-review agent.

/// The sentence with each run of white space as one space.
pub(super) fn normalise(sentence: &str) -> String {
    sentence.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// A clause keyword, in the order a sentence may combine them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Keyword {
    While,
    When,
    If,
    Where,
}

/// The delimiters that split the text before the main clause, and the keyword each one begins.
const DELIMITERS: [(&str, Keyword); 3] = [
    (", while ", Keyword::While),
    (", when ", Keyword::When),
    (", if ", Keyword::If),
];

/// The keyword a sentence starts with, and the text after it.
fn leading_keyword(text: &str) -> Option<(Keyword, &str)> {
    [
        ("While ", Keyword::While),
        ("When ", Keyword::When),
        ("Where ", Keyword::Where),
        ("If ", Keyword::If),
    ]
    .into_iter()
    .find_map(|(word, keyword)| text.strip_prefix(word).map(|rest| (keyword, rest)))
}

/// Where the word `shall` stands, when it stands exactly once: a word is a run of ASCII letters.
fn only_shall(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut found = text.match_indices("shall").filter(|(at, word)| {
        let before = at.checked_sub(1).and_then(|index| bytes.get(index));
        let after = bytes.get(at.saturating_add(word.len()));
        !before.is_some_and(u8::is_ascii_alphabetic) && !after.is_some_and(u8::is_ascii_alphabetic)
    });
    match (found.next(), found.next()) {
        (Some((at, _)), None) => Some(at),
        _ => None,
    }
}

/// The clauses before the main clause: the first one by its leading keyword, the others where
/// `, while `, `, when ` and `, if ` begin.
///
/// The next place of each delimiter is kept, and a delimiter is searched for again only when the
/// text has gone past its last place, so every part of the text is searched once for each delimiter.
fn clauses(preceding: &str) -> Option<Vec<(Keyword, &str)>> {
    let (first, rest) = leading_keyword(preceding)?;
    let mut cursor = preceding.len().saturating_sub(rest.len());
    let mut keyword = first;
    let mut found = Vec::new();
    // For each delimiter: where it was found at or after the cursor, and whether none is left.
    let mut places: [(Option<usize>, bool); 3] = [(None, false); 3];
    loop {
        let next = DELIMITERS
            .iter()
            .zip(places.iter_mut())
            .filter_map(|((delimiter, next), (at, exhausted))| {
                if at.is_none_or(|place| place < cursor) && !*exhausted {
                    *at = preceding
                        .get(cursor..)
                        .and_then(|text| text.find(delimiter))
                        .map(|place| place.saturating_add(cursor));
                    *exhausted = at.is_none();
                }
                at.filter(|place| *place >= cursor)
                    .map(|place| (place, *delimiter, *next))
            })
            .min_by_key(|(place, _, _)| *place);
        if let Some((at, delimiter, next_keyword)) = next {
            found.push((keyword, preceding.get(cursor..at)?));
            cursor = at.saturating_add(delimiter.len());
            keyword = next_keyword;
        } else {
            found.push((keyword, preceding.get(cursor..)?));
            return Some(found);
        }
    }
}

/// Whether the clauses are in order: each has text, While then When then If each at most once, and
/// a Where clause stands alone.
fn clauses_in_order(found: &[(Keyword, &str)]) -> bool {
    let each_has_text = found.iter().all(|(_, text)| !text.trim().is_empty());
    let keywords: Vec<Keyword> = found.iter().map(|(keyword, _)| *keyword).collect();
    let ordered = if keywords.contains(&Keyword::Where) {
        keywords == [Keyword::Where]
    } else {
        keywords.windows(2).all(|pair| pair.first() < pair.get(1))
    };
    each_has_text && ordered
}

/// Whether the sentence takes one of the EARS shapes.
pub(super) fn is_ears(sentence: &str) -> bool {
    let text = normalise(sentence);
    shape_of(&text).is_some()
}

fn shape_of(text: &str) -> Option<()> {
    let body = text.strip_suffix('.')?;
    let at = only_shall(text).filter(|at| *at <= body.len())?;
    let (before, after) = body.split_at_checked(at)?;
    let before = before.strip_suffix(' ')?;
    let response = after.strip_prefix("shall ")?;
    if response.trim().is_empty() {
        return None;
    }
    if let Some(subject) = before.strip_prefix("The ") {
        (!subject.trim().is_empty()).then_some(())
    } else {
        let (preceding, main) = before.rsplit_once(", ")?;
        let found = clauses(preceding)?;
        let last = found.last().map(|(keyword, _)| *keyword)?;
        let subject = if last == Keyword::If {
            main.strip_prefix("then the ")?
        } else {
            main.strip_prefix("the ")?
        };
        (clauses_in_order(&found) && !subject.trim().is_empty()).then_some(())
    }
}

/// The words the gr-spec skill bans as unmeasurable, in the order a finding names them.
const UNMEASURABLE: [&str; 7] = [
    "fast",
    "quickly",
    "user-friendly",
    "appropriate",
    "etc.",
    "as needed",
    "and/or",
];

/// The first banned word the sentence holds, compared ignoring ASCII case where the characters
/// next to it are not ASCII letters or digits.
pub(super) fn unmeasurable_word(sentence: &str) -> Option<&'static str> {
    let text = normalise(sentence).to_ascii_lowercase();
    let bytes = text.as_bytes();
    UNMEASURABLE.into_iter().find(|word| {
        text.match_indices(word).any(|(at, found)| {
            let before = at.checked_sub(1).and_then(|index| bytes.get(index));
            let after = bytes.get(at.saturating_add(found.len()));
            !before.is_some_and(u8::is_ascii_alphanumeric)
                && !after.is_some_and(u8::is_ascii_alphanumeric)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::{is_ears, unmeasurable_word};

    #[test]
    fn the_five_shapes_are_accepted() {
        for sentence in [
            "The system shall keep the order total.",
            "When the customer pays, the system shall send a receipt.",
            "While an order is open, the system shall accept new items.",
            "Where a voucher is enabled, the billing service shall apply it.",
            "If the card is declined, then the system shall keep the order open.",
        ] {
            assert!(is_ears(sentence), "{sentence}");
        }
    }

    #[test]
    fn while_when_and_if_combine_in_that_order() {
        assert!(is_ears(
            "While an order is open, when the customer applies a voucher that has expired, the system shall keep the order total unchanged."
        ));
        assert!(is_ears(
            "While an order is open, when the customer pays, if the card is declined, then the system shall keep it open."
        ));
        assert!(!is_ears(
            "When the customer pays, while an order is open, the system shall keep it open."
        ));
        assert!(!is_ears(
            "If a card is declined, when the customer pays, then the system shall keep it open."
        ));
        assert!(!is_ears(
            "When a pays, when b pays, the system shall keep it open."
        ));
    }

    #[test]
    fn where_stands_alone() {
        assert!(!is_ears(
            "Where a flag is on, when a pays, the system shall act."
        ));
    }

    #[test]
    fn a_sentence_outside_every_shape_is_refused() {
        for sentence in [
            "The system shall keep the order total",
            "The system should keep the order total.",
            "The system shall keep the total and shall send a receipt.",
            "The system shall.",
            "Shall the system keep the total.",
            "When the customer pays the system shall send a receipt.",
            "When the customer pays, system shall send a receipt.",
            "If the card is declined, the system shall keep the order open.",
            "When the customer pays, then the system shall send a receipt.",
            "When , the system shall send a receipt.",
            "The shall keep the order.",
            "Users shall be happy.",
            "",
        ] {
            assert!(!is_ears(sentence), "{sentence}");
        }
    }

    #[test]
    fn a_word_that_holds_shall_is_not_the_word() {
        assert!(is_ears("The system shall keep the shallow copy."));
    }

    #[test]
    fn white_space_runs_count_as_one_space() {
        assert!(is_ears(
            "When   the customer pays,\n the system   shall send a receipt."
        ));
    }

    #[test]
    fn an_unmeasurable_word_is_found_only_as_a_whole_word_ignoring_case() {
        assert_eq!(
            unmeasurable_word("The system shall respond Quickly."),
            Some("quickly")
        );
        assert_eq!(
            unmeasurable_word("The system shall be user-friendly."),
            Some("user-friendly")
        );
        assert_eq!(
            unmeasurable_word("The system shall list a, b, etc."),
            Some("etc.")
        );
        assert_eq!(
            unmeasurable_word("The system shall export CSV and/or JSON."),
            Some("and/or")
        );
        assert_eq!(
            unmeasurable_word("The system shall retry as needed."),
            Some("as needed")
        );
        assert_eq!(
            unmeasurable_word("The system shall fastidiously check the breakfast."),
            None
        );
        assert_eq!(
            unmeasurable_word("The system shall use the appropriateness table."),
            None
        );
    }
}
