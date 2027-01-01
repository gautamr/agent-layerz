//! Laws of the archive plan (spec §9.6 "Archive", "Links", "Read limits"; decision-60): what holds
//! for every change, and the time bounds on large stores.

use proptest::prelude::*;

use super::archive::{
    ARCH, COMMIT, DELTAS, Git, SPEC, after_of, change, deltas_md, design_md, living, modified,
    plan, plan_ok, removed, req, store, text_of,
};
use super::design_laws::growth_is_linear;
use super::{Memory, clean, found};
use crate::spec::ArchivePlan;

/// The store as archive leaves it: the merged files in place, the change's files in the archive
/// folder and none in the change's folder.
fn applied(before: &Memory, plan: &ArchivePlan) -> Memory {
    let merged = plan.files().iter().fold(before.clone(), |store, file| {
        store.put(&file.file().path_text(), file.after())
    });
    plan.folder().files().iter().fold(
        plan.folder().files().keys().fold(merged, |store, name| {
            store.without(&format!("specs/changes/{}/{name}", plan.change()))
        }),
        |store, (name, text)| {
            store.put(
                &format!("specs/archive/{}/{name}", plan.target().as_str()),
                text,
            )
        },
    )
}

/// What a change does to one of the blocks that the living spec holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Keep,
    Modify,
    Remove,
}

/// A change over a living spec of `ops.len() + 1` blocks, of which the first is always kept, and
/// `added` blocks that it adds; the store, the history that matches it and the spec that the merge
/// must give.
struct Case {
    store: Memory,
    git: Git,
    expected: String,
}

fn case(ops: &[Op], added: u32) -> Case {
    let ids: Vec<u32> = (1..=u32::try_from(ops.len()).unwrap_or(0).saturating_add(1)).collect();
    let post = "\n## Notes\n\nProse.\n";
    let spec = living(
        &ids.iter().map(|n| req(*n, "answer")).collect::<Vec<_>>(),
        post,
    );
    let all: Vec<(u32, Op)> = ids
        .iter()
        .skip(1)
        .copied()
        .zip(ops.iter().copied())
        .collect();
    let changed: Vec<String> = all
        .iter()
        .filter(|(_, op)| *op == Op::Modify)
        .map(|(n, _)| modified(*n, COMMIT, "answer twice"))
        .collect();
    let gone: Vec<String> = all
        .iter()
        .filter(|(_, op)| *op == Op::Remove)
        .map(|(n, _)| removed(*n, COMMIT))
        .collect();
    let new_ids: Vec<u32> = (0..added).map(|n| 100_u32.saturating_add(n)).collect();
    let new_blocks: Vec<String> = new_ids.iter().map(|n| req(*n, "answer")).collect();
    let touched: Vec<String> = all
        .iter()
        .filter(|(_, op)| *op != Op::Keep)
        .map(|(n, _)| *n)
        .chain(new_ids.iter().copied())
        .map(|n| format!("REQ-ORD-{n:03}"))
        .collect();
    let touched_refs: Vec<&str> = touched.iter().map(String::as_str).collect();
    let after: Vec<String> = ids
        .iter()
        .map(|n| {
            let op = all
                .iter()
                .find(|(id, _)| id == n)
                .map_or(Op::Keep, |(_, op)| *op);
            (n, op)
        })
        .filter(|(_, op)| *op != Op::Remove)
        .map(|(n, op)| match op {
            Op::Modify => req(*n, "answer twice"),
            Op::Keep | Op::Remove => req(*n, "answer"),
        })
        .chain(new_blocks.iter().cloned())
        .collect();
    Case {
        store: store(
            &spec,
            &deltas_md(&new_blocks, &changed, &gone),
            &design_md(&touched_refs, ""),
        ),
        git: Git::default().with(COMMIT, SPEC, &spec),
        expected: living(&after, post),
    }
}

fn ops() -> impl Strategy<Value = Vec<Op>> {
    proptest::collection::vec(
        prop_oneof![Just(Op::Keep), Just(Op::Modify), Just(Op::Remove)],
        0..6,
    )
}

proptest! {
    /// Spec §9.6 "Archive" 4: every byte outside the touched spans stays, a MODIFIED block is
    /// replaced in place, a REMOVED one goes with its span and an ADDED one goes after the last.
    #[test]
    fn every_byte_outside_the_touched_spans_stays(ops in ops(), added in 0_u32..4) {
        let case = case(&ops, added);
        prop_assume!(ops.iter().any(|op| *op != Op::Keep) || added > 0);
        let mut git = case.git;
        let result = plan(&case.store, &mut git);
        let plan = result.expect("a plan");
        prop_assert_eq!(after_of(&plan, SPEC), case.expected);
    }

    /// Spec §9.6 "Archive" 6: the store after a merge that archive accepts lints clean.
    #[test]
    fn merge_then_lint_is_clean(ops in ops(), added in 0_u32..4) {
        let case = case(&ops, added);
        prop_assume!(ops.iter().any(|op| *op != Op::Keep) || added > 0);
        let mut git = case.git;
        let plan = plan(&case.store, &mut git).expect("a plan");
        prop_assert_eq!(found(&applied(&case.store, &plan)), Vec::<String>::new());
    }

    /// Spec §9.6 "Archive": the same inputs give the same bytes, and the history is asked once.
    #[test]
    fn the_same_inputs_give_the_same_plan_and_one_history_read(ops in ops(), added in 0_u32..4) {
        let case = case(&ops, added);
        prop_assume!(ops.iter().any(|op| matches!(op, Op::Modify | Op::Remove)));
        let (mut one, mut two) = (case.git.clone(), case.git);
        let first = plan_ok(&case.store, &mut one);
        let second = plan_ok(&case.store, &mut two);
        prop_assert_eq!(first, second);
        prop_assert_eq!(one.asked.len(), 1);
    }
}

/// Spec §9.6 "Archive" 4: REMOVED as the last block of the last section, together with an ADDED
/// one, merges the same as the two alone.
#[test]
fn a_removed_last_block_together_with_an_added_one_merges_as_each_alone() {
    let spec = living(&[req(1, "answer"), req(2, "answer")], "");
    let delta = |added: &[String], gone: &[String]| {
        store(
            &spec,
            &deltas_md(added, &[], gone),
            &design_md(&["REQ-ORD-002", "REQ-ORD-004"], ""),
        )
    };
    let both = delta(&[req(4, "answer")], &[removed(2, COMMIT)]);
    let plan = plan_ok(&both, &mut Git::default().with(COMMIT, SPEC, &spec));
    let merged = after_of(&plan, SPEC);
    assert!(
        merged.contains(&req(4, "answer")) && !merged.contains("REQ-ORD-002"),
        "{merged}"
    );
    assert_eq!(found(&applied(&both, &plan)), Vec::<String>::new());
}

/// Spec §9.6 "Archive" 4: the block goes after the last section when a file holds several.
#[test]
fn a_file_with_several_requirements_sections_gets_the_block_in_the_last() {
    let spec = format!(
        "{}\n## Notes\n\nProse.\n\n## Requirements\n\n{}",
        living(&[req(1, "answer")], ""),
        req(2, "answer")
    );
    let store = store(
        &spec,
        &deltas_md(&[req(4, "answer")], &[], &[]),
        &design_md(&["REQ-ORD-004"], ""),
    );
    let after = after_of(&plan_ok(&store, &mut Git::default()), SPEC);
    assert_eq!(after, format!("{spec}\n{}", req(4, "answer")));
}

/// Spec §9.6 "Archive" 5 and "The archive": REMOVED ids stay used, because the change's folder
/// keeps its deltas, so no later change may add one again (SPEC112).
#[test]
fn removed_ids_stay_recorded_in_the_archive_folder() {
    let spec = living(&[req(1, "answer"), req(2, "answer")], "");
    let before = store(
        &spec,
        &deltas_md(&[], &[], &[removed(2, COMMIT)]),
        &design_md(&["REQ-ORD-002"], ""),
    );
    let plan = plan_ok(&before, &mut Git::default().with(COMMIT, SPEC, &spec));
    let deltas = text_of(&before, DELTAS);
    assert_eq!(
        plan.folder().files().get("deltas.md").map(String::as_str),
        Some(deltas.as_str())
    );
    let after = applied(&before, &plan)
        .put(
            "specs/changes/again/proposal.md",
            &super::PROPOSAL.replace("refunds", "again"),
        )
        .put(
            "specs/changes/again/deltas.md",
            &deltas_md(&[req(2, "answer")], &[], &[]).replace("refunds", "again"),
        );
    let found = found(&after);
    assert_eq!(found, ["specs/changes/again/deltas.md:5 SPEC112"]);
}

/// Spec §9.6 "Archive" 4: an element that the change leaves alone keeps its `Addresses:` line.
#[test]
fn untouched_citations_of_an_element_are_kept() {
    let plan = plan_ok(&clean(), &mut Git::default());
    let before = text_of(&clean(), ARCH);
    let after = after_of(&plan, ARCH);
    assert!(after.starts_with(&before), "{after}");
    assert!(after.contains("Addresses: REQ-ORD-001\n"));
}

/// Spec §9.6 "Archive" 4 and "Elements": a modified element keeps the citations of requirements that
/// the change does not touch, and the store after the merge lints clean.
#[test]
fn a_modified_element_keeps_its_untouched_citations() {
    let design = format!(
        "# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-002\n\n## Architecture MODIFIED\n\n### ARC-ORD-001 Order store\nBased on: {COMMIT}\n\nThe order store keeps each order, its total and its refunds.\nAddresses: REQ-ORD-001, REQ-ORD-002\n\nWas: the order store keeps each order and its total.\n"
    );
    let before = clean().put(super::archive::DESIGN, &design);
    let mut git = Git::default().with(COMMIT, ARCH, &text_of(&before, ARCH));
    let plan = plan_ok(&before, &mut git);
    let after = after_of(&plan, ARCH);
    assert!(
        after.contains("Addresses: REQ-ORD-001, REQ-ORD-002\n"),
        "{after}"
    );
    assert!(
        !after.contains("Was:") && !after.contains("Based on:"),
        "{after}"
    );
    assert_eq!(found(&applied(&before, &plan)), Vec::<String>::new());
}

/// Spec §9.6 "Archive" 6: an error in the folder of another open change is no refusal but a note.
#[test]
fn an_error_in_another_open_change_after_the_merge_is_a_note_and_no_refusal() {
    let spec = living(&[req(1, "answer"), req(2, "answer")], "");
    let other_deltas =
        deltas_md(&[], &[modified(2, COMMIT, "answer twice")], &[]).replace("refunds", "other");
    let before = store(
        &spec,
        &deltas_md(&[], &[], &[removed(2, COMMIT)]),
        &design_md(&["REQ-ORD-002"], ""),
    )
    .put(
        "specs/changes/other/proposal.md",
        &super::PROPOSAL.replace("refunds", "other"),
    )
    .put("specs/changes/other/deltas.md", &other_deltas);
    let mut git = Git::default().with(COMMIT, SPEC, &spec);
    let result = plan(&before, &mut git);
    let plan = result.expect("a plan with notes");
    assert_ne!(plan.notes(), []);
    assert!(
        plan.notes()
            .iter()
            .all(|note| note.path().starts_with("specs/changes/other/"))
    );
}

/// Spec §9.6 "Archive": the plan names the change and the archive folder of the UTC day.
#[test]
fn the_plan_names_the_change_and_the_archive_folder() {
    let plan = plan_ok(&clean(), &mut Git::default());
    assert_eq!(plan.change(), &change());
    assert_eq!(plan.target().as_str(), "2027-01-15-refunds");
}

// ---- time bounds ----

fn time_of(build: &Memory) -> std::time::Duration {
    super::design_laws::best_of(7, || {
        drop(plan(
            build,
            &mut Git::default().with(COMMIT, SPEC, &text_of(build, SPEC)),
        ));
    })
}

/// A living spec of `size` blocks, of which one is modified and one added.
fn many_blocks(size: u32) -> Memory {
    let blocks: Vec<String> = (1..=size).map(|n| req(n, "answer")).collect();
    let spec = living(&blocks, "\n## Notes\n");
    let last = size;
    store(
        &spec,
        &deltas_md(
            &[req(size.saturating_add(10), "answer")],
            &[modified(last, COMMIT, "answer twice")],
            &[],
        ),
        &design_md(
            &[
                &format!("REQ-ORD-{last:03}"),
                &format!("REQ-ORD-{:03}", size.saturating_add(10)),
            ],
            "",
        ),
    )
}

#[test]
fn four_times_the_blocks_take_less_than_eight_times_the_time() {
    growth_is_linear(many_blocks, 80, time_of);
}

/// One ADDED block whose text holds `size` links into the change's folder.
fn many_links(size: u32) -> Memory {
    let links = (0..size).fold(String::new(), |text, n| {
        let end = if n % 10 == 9 { "\n" } else { " " };
        text + &format!("[l{n}](design.md#n{n}){end}")
    });
    let block = req(4, "answer").replacen("Scenario:", &format!("See {links}\n\nScenario:"), 1);
    store(
        &living(&[req(1, "answer")], ""),
        &deltas_md(&[block], &[], &[]),
        &design_md(&["REQ-ORD-004"], ""),
    )
}

#[test]
fn four_times_the_links_take_less_than_eight_times_the_time() {
    growth_is_linear(many_links, 400, time_of);
}

/// `size` folders of contexts beside the context of the change.
fn many_contexts(size: u32) -> Memory {
    (0..size).fold(
        many_blocks(60).without("specs/README.md"),
        |store, context| store.put(&format!("specs/ctx-{context}/.gitkeep"), ""),
    )
}

#[test]
fn four_times_the_contexts_take_less_than_eight_times_the_time() {
    growth_is_linear(many_contexts, 300, time_of);
}

/// `size` other open changes that each add one requirement.
fn many_open_changes(size: u32) -> Memory {
    (0..size).fold(many_blocks(60), |store, other| {
        let n = 1_000_u32.saturating_add(other);
        store
            .put(
                &format!("specs/changes/c{other}/proposal.md"),
                &super::PROPOSAL.replace("refunds", &format!("c{other}")),
            )
            .put(
                &format!("specs/changes/c{other}/deltas.md"),
                &deltas_md(&[req(n, "answer")], &[], &[]).replace("refunds", &format!("c{other}")),
            )
    })
}

#[test]
fn four_times_the_open_changes_take_less_than_eight_times_the_time() {
    growth_is_linear(many_open_changes, 100, time_of);
}
