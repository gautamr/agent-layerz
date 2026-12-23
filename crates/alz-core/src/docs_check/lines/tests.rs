//! Spec §9.5 "Lines", "History ids" and "Pointers, not narration": DOC102, DOC103 and DOC104 read a
//! doc as lines.

use super::{Breach, Found, Reads, breaches, lines_of};
use crate::stack::docs::HistoryTemplate;

fn template(text: &str) -> HistoryTemplate {
    HistoryTemplate::try_from(text).expect("a template of the grammar")
}

fn read(text: &str) -> Vec<(u32, Breach)> {
    read_with(text, &[HistoryTemplate::task()], Reads::All)
}

fn read_with(text: &str, templates: &[HistoryTemplate], reads: Reads) -> Vec<(u32, Breach)> {
    breaches(&lines_of(text), templates, reads)
        .into_iter()
        .map(|Found { line, breach }| (line.get(), breach))
        .collect()
}

fn task(template: usize) -> Breach {
    Breach::TaskId(template)
}

#[test]
fn a_line_that_names_a_task_by_the_default_template_is_doc102_at_its_line() {
    assert_eq!(
        read("# Payments\n\nMoney moves. Done in task-180.\n"),
        vec![(3, task(0))]
    );
}

#[test]
fn task_ids_match_ignoring_case_with_a_dot_or_punctuation_after_the_digits() {
    for line in [
        "TASK-180.1",
        "(Task-7)",
        "see task-12, task-13",
        "x task-1.",
    ] {
        assert_eq!(read(line), vec![(1, task(0))], "{line}");
    }
}

#[test]
fn an_id_inside_a_longer_word_or_without_digits_is_no_task_id() {
    for line in [
        "subtask-1",
        "task-12a",
        "task-1_",
        "my_task-5",
        "the text task-<n>",
        "task-",
        "task-x",
    ] {
        assert_eq!(read(line), vec![], "{line}");
    }
}

#[test]
fn a_pointer_to_one_decision_by_its_id_is_not_narration() {
    for line in [
        "See decision-12",
        "Serves story-3 and decision-4.",
        "ref: decision-12",
    ] {
        assert_eq!(read(line), vec![], "{line}");
    }
}

#[test]
fn a_decision_template_in_history_ids_makes_that_id_a_history_id() {
    let templates = [HistoryTemplate::task(), template("decision-<n>")];
    assert_eq!(
        read_with("See decision-12", &templates, Reads::All),
        vec![(1, task(1))]
    );
}

#[test]
fn a_line_gives_one_finding_naming_the_first_template_that_matched() {
    let templates = [
        HistoryTemplate::task(),
        template("T-<n>"),
        template("PROJ-<n>"),
    ];
    assert_eq!(
        read_with("PROJ-4 then T-5 then task-6", &templates, Reads::All),
        vec![(1, task(0))]
    );
    assert_eq!(
        read_with("PROJ-4 then T-5", &templates, Reads::All),
        vec![(1, task(1))]
    );
}

#[test]
fn a_prefix_that_is_all_digits_cannot_make_the_match_slow_or_wrong() {
    let long = "1".repeat(200_000);
    assert_eq!(
        read_with(&long, &[template("1<n>")], Reads::All),
        vec![(1, task(0))]
    );
    assert_eq!(
        read_with(&format!("x{long}"), &[template("1<n>")], Reads::All),
        vec![]
    );
}

#[test]
fn moves_and_reviews_that_start_a_line_are_doc103() {
    for line in [
        "Moved by the platform team",
        "moved from the wiki",
        "- moved to docs/b.md",
        "> **Moved on 2026-01-02**",
        "1. reviewed by an architect",
        "  * _approved by legal_",
        "signed off by: lead",
        "moved here",
    ] {
        assert_eq!(read(line), vec![(1, Breach::Narration)], "{line}");
    }
}

#[test]
fn a_phrase_inside_a_sentence_or_followed_by_a_letter_is_no_narration() {
    for line in [
        "The page was moved by hand.",
        "movedby",
        "moved bystanders",
        "Moving to the new layout",
        "removed by",
        "reviewed",
    ] {
        assert_eq!(read(line), vec![], "{line}");
    }
}

#[test]
fn a_changelog_or_history_heading_is_doc104() {
    for heading in [
        "# Changelog",
        "## History",
        "### Revision History ###",
        "   #### **Document history:**",
        "# change   log",
        "## Changes",
        "#",
    ] {
        let expected = if heading == "#" {
            vec![]
        } else {
            vec![(1, Breach::HistoryHeading)]
        };
        assert_eq!(read(heading), expected, "{heading}");
    }
}

#[test]
fn other_headings_setext_headings_and_seven_hashes_are_not_doc104() {
    for text in [
        "# Order history of a customer",
        "#History",
        "####### History",
        "    # History",
        "History\n=======",
        "A history of payments",
    ] {
        assert_eq!(read(text), vec![], "{text}");
    }
}

#[test]
fn the_changelog_in_the_root_is_exempt_from_doc104_only() {
    let text = "# Changelog\n\nDone in task-5.\nmoved by hand\n";
    assert_eq!(
        read_with(text, &[HistoryTemplate::task()], Reads::ExceptHeadings),
        vec![(3, task(0)), (4, Breach::Narration)]
    );
}

#[test]
fn a_closed_front_matter_block_is_not_read_and_an_unclosed_one_is() {
    assert_eq!(
        read("---\nref: task-1\nowner: moved by\n---\nbody task-2\n"),
        vec![(5, task(0))]
    );
    assert_eq!(read("---\nref: task-1\nbody\n"), vec![(2, task(0))]);
}

#[test]
fn fenced_code_is_not_read_and_a_fence_runs_to_the_matching_close_or_the_end() {
    let text =
        "a\n```\ntask-1\n```\ntask-2\n~~~~\ntask-3\n~~~\ntask-4\n~~~~\ntask-5\n```\ntask-6\n";
    assert_eq!(read(text), vec![(5, task(0)), (11, task(0))]);
}

#[test]
fn inline_code_links_and_html_comments_are_read_like_the_rest_of_the_line() {
    for line in ["`task-1`", "[task-1](x)", "<!-- task-1 -->"] {
        assert_eq!(read(line), vec![(1, task(0))], "{line}");
    }
}

#[test]
fn lines_are_counted_from_one_drop_a_carriage_return_and_skip_a_byte_order_mark() {
    assert_eq!(
        read("\u{feff}moved by x\r\nok\r\n# History\r\n"),
        vec![(1, Breach::Narration), (3, Breach::HistoryHeading)]
    );
}

#[test]
fn a_fence_opened_inside_front_matter_hides_nothing_of_the_body() {
    let text = "---\nnote: |\n  ```\ncreated: 2026-01-15\n---\nBuilt in task-7.\nMoved by hand\n## History\n";
    assert_eq!(
        read(text),
        vec![
            (6, task(0)),
            (7, Breach::Narration),
            (8, Breach::HistoryHeading)
        ]
    );
}

#[test]
fn a_closing_sequence_of_hashes_counts_only_after_a_space() {
    assert_eq!(read("## History ##"), vec![(1, Breach::HistoryHeading)]);
    assert_eq!(read("## History #"), vec![(1, Breach::HistoryHeading)]);
    assert_eq!(read("## History#"), Vec::new());
    assert_eq!(read("## History\\#"), Vec::new());
}

#[test]
fn a_very_long_run_of_list_numbers_is_read_in_linear_time_without_recursion() {
    let line = format!("{}Moved by hand", "1. ".repeat(200_000));
    assert_eq!(read(&line), vec![(1, Breach::Narration)]);
}
