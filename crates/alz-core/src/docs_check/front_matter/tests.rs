//! Spec §9.5 "Front matter": DOC107 and DOC108.

use super::{Block, Problem, Verdict, block, judge};
use crate::docs_check::lines::lines_of;
use crate::stack::docs::FrontMatterKey;

fn key(text: &str) -> FrontMatterKey {
    FrontMatterKey::try_from(text).expect("a front matter key")
}

fn verdict(text: &str, extra: &[&str]) -> Verdict {
    let extra: Vec<FrontMatterKey> = extra.iter().map(|text| key(text)).collect();
    judge(&lines_of(text), &extra)
}

/// The problems as (line, message).
fn problems(text: &str, extra: &[&str]) -> Vec<(u32, String)> {
    match verdict(text, extra) {
        Verdict::Invalid(problems) => problems
            .into_iter()
            .map(|Problem { line, message }| (line.get(), message.to_string()))
            .collect(),
        Verdict::Absent => vec![(0, "absent".to_owned())],
        Verdict::Valid => Vec::new(),
    }
}

const VALID: &str =
    "---\ncreated: 2026-01-15\nlast-reviewed: 2026-02-01\nowner: architect\n---\n# T\n";

#[test]
fn a_block_with_the_three_keys_is_valid() {
    assert_eq!(verdict(VALID, &[]), Verdict::Valid);
}

#[test]
fn quoted_dates_a_board_handle_and_a_ref_are_valid() {
    let text = "---\ncreated: \"2024-02-29\"\nlast-reviewed: '2024-02-29'\nowner: '@payments-team'\nref: decision-12\nstatus: draft\n---\n";
    assert_eq!(verdict(text, &["status"]), Verdict::Valid);
}

#[test]
fn the_block_ends_at_three_dots_trailing_spaces_are_allowed_and_a_bom_is_skipped() {
    let text = "\u{feff}---  \ncreated: 2026-01-15\nlast-reviewed: 2026-01-15\nowner: architect\n...  \nbody\n";
    assert_eq!(verdict(text, &[]), Verdict::Valid);
    assert_eq!(
        block(&lines_of("---\na: 1\n...\n")),
        Block::Closed { lines: 3 }
    );
}

#[test]
fn a_doc_that_does_not_start_with_the_marker_has_no_front_matter_doc107() {
    for text in [
        "# Title\n",
        "",
        "\n---\ncreated: 2026-01-15\n---\n",
        "----\n",
    ] {
        assert_eq!(verdict(text, &[]), Verdict::Absent, "{text:?}");
    }
}

#[test]
fn a_block_that_is_not_closed_is_doc108_at_line_one() {
    assert_eq!(
        problems("---\ncreated: 2026-01-15\n", &[]),
        vec![(1, "front matter is not closed".to_owned())]
    );
}

#[test]
fn a_block_that_is_not_yaml_a_mapping_or_has_a_duplicate_key_is_doc108_at_line_one() {
    for text in [
        "---\ncreated: [\n---\n",
        "---\n- a\n- b\n---\n",
        "---\njust text\n---\n",
        "---\ncreated: 2026-01-15\ncreated: 2026-01-16\nlast-reviewed: 2026-01-16\nowner: x\n---\n",
        "---\nowner: !!python/object x\n---\n",
    ] {
        let found = problems(text, &[]);
        assert_eq!(found.len(), 1, "{text:?}: {found:?}");
        assert_eq!(found.first().map(|(line, _)| *line), Some(1), "{text:?}");
    }
}

#[test]
fn a_missing_or_null_required_key_is_doc108_at_line_one_naming_the_key() {
    assert_eq!(
        problems("---\ncreated: 2026-01-15\nowner:\n---\n", &[]),
        vec![
            (1, "last-reviewed is missing".to_owned()),
            (1, "owner is missing".to_owned())
        ]
    );
    assert_eq!(
        problems("---\n---\n", &[]),
        vec![
            (1, "created is missing".to_owned()),
            (1, "last-reviewed is missing".to_owned()),
            (1, "owner is missing".to_owned())
        ]
    );
}

#[test]
fn a_date_that_is_not_a_real_day_is_doc108_at_the_line_of_its_key() {
    for bad in [
        "2026-02-30",
        "2026-13-01",
        "2026-1-5",
        "20260115",
        "2026-01-15T00:00",
        "2026/01/15",
        "2023-02-29",
        "15 Jan 2026",
        "2026-00-10",
        "2026-01-00",
    ] {
        let text =
            format!("---\nowner: architect\ncreated: {bad}\nlast-reviewed: 2026-02-01\n---\n");
        assert_eq!(
            problems(&text, &[]),
            vec![(3, "created is not a date written YYYY-MM-DD".to_owned())],
            "{bad}"
        );
    }
}

#[test]
fn a_date_is_read_as_written_and_never_as_a_yaml_timestamp_or_number() {
    for bad in ["2026-01-15 10:00:00", "20260115", "2026.5"] {
        let text = format!("---\ncreated: {bad}\nlast-reviewed: 2026-02-01\nowner: x\n---\n");
        assert_eq!(problems(&text, &[]).len(), 1, "{bad}");
    }
    assert_eq!(
        verdict(
            "---\ncreated: 2024-02-29\nlast-reviewed: 2024-02-29\nowner: x\n---\n",
            &[]
        ),
        Verdict::Valid
    );
}

#[test]
fn last_reviewed_before_created_is_doc108_at_the_line_of_last_reviewed() {
    assert_eq!(
        problems(
            "---\ncreated: 2026-03-01\nlast-reviewed: 2026-02-28\nowner: architect\n---\n",
            &[]
        ),
        vec![(3, "last-reviewed is before created".to_owned())]
    );
}

#[test]
fn an_owner_is_a_role_or_a_board_handle_and_never_a_name_or_an_address() {
    for bad in [
        "Jane Doe",
        "jane@example.com",
        "Architect",
        "@",
        "@a b",
        "1role",
        "@name!",
    ] {
        let text =
            format!("---\ncreated: 2026-01-15\nlast-reviewed: 2026-01-15\nowner: \"{bad}\"\n---\n");
        assert_eq!(
            problems(&text, &[]),
            vec![(4, "owner is not a role or a board handle".to_owned())],
            "{bad}"
        );
    }
    for good in ["architect", "backend-engineer", "@payments-team", "@a_b-9"] {
        let text = format!(
            "---\ncreated: 2026-01-15\nlast-reviewed: 2026-01-15\nowner: \"{good}\"\n---\n"
        );
        assert_eq!(verdict(&text, &[]), Verdict::Valid, "{good}");
    }
}

#[test]
fn ref_is_optional_one_id_and_a_list_is_doc108() {
    let head = "---\ncreated: 2026-01-15\nlast-reviewed: 2026-01-15\nowner: architect\n";
    assert_eq!(verdict(&format!("{head}ref:\n---\n"), &[]), Verdict::Valid);
    for bad in [
        "[decision-1, decision-2]",
        "\"two words\"",
        "\"\"",
        "{a: b}",
    ] {
        assert_eq!(
            problems(&format!("{head}ref: {bad}\n---\n"), &[]),
            vec![(5, "ref is not one id".to_owned())],
            "{bad}"
        );
    }
}

#[test]
fn a_key_of_docs_front_matter_is_required_and_a_scalar_with_a_value() {
    let head = "---\ncreated: 2026-01-15\nlast-reviewed: 2026-01-15\nowner: architect\n";
    assert_eq!(
        problems(&format!("{head}---\n"), &["status"]),
        vec![(1, "status is missing".to_owned())]
    );
    assert_eq!(
        problems(&format!("{head}status: draft\n---\n"), &["status"]),
        vec![]
    );
    assert_eq!(
        problems(&format!("{head}status: 3\n---\n"), &["status"]),
        vec![]
    );
    for bad in ["[a]", "{a: b}", "\"  \""] {
        assert_eq!(
            problems(&format!("{head}status: {bad}\n---\n"), &["status"]),
            vec![(5, "status is not a scalar with a value".to_owned())],
            "{bad}"
        );
    }
}

#[test]
fn the_problems_of_one_doc_come_in_the_order_of_the_spec_and_never_print_a_value() {
    let text =
        "---\nstatus: [x]\nref: [y]\nowner: Jane Doe\nlast-reviewed: nope\ncreated: nope\n---\n";
    let found = problems(text, &["status"]);
    assert_eq!(
        found,
        vec![
            (6, "created is not a date written YYYY-MM-DD".to_owned()),
            (
                5,
                "last-reviewed is not a date written YYYY-MM-DD".to_owned()
            ),
            (4, "owner is not a role or a board handle".to_owned()),
            (3, "ref is not one id".to_owned()),
            (2, "status is not a scalar with a value".to_owned()),
        ]
    );
    assert!(
        found
            .iter()
            .all(|(_, text)| !text.contains("Jane") && !text.contains("nope"))
    );
}
