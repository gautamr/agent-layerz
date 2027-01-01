//! Laws of the archive plan (spec §9.6 "Archive", "Links", "Read limits"; decision-60): what holds
//! for every change, and the time bounds on large stores.

use std::time::Duration;

use proptest::prelude::*;

use super::README;
use super::archive::{
    ARCH, COMMIT, DELTAS, Git, SPEC, after_of, change, deltas_md, design_md, living, modified,
    plan, plan_ok, removed, req, store, text_of,
};
use super::archive::{DESIGN, day, kebab, modified as modified_block, plan_for, printed};
use super::{Memory, clean, found};
use crate::path::SafeRelPath;
use crate::spec::ArchivePlan;
use crate::spec::archive::recorded::tally;
use crate::spec::{
    ArchiveError, AtCommit, Contents, History, HistoryFailure, KebabName, Listing, LivingFile,
    Presence, SourceFailure, SpecSource, archive,
};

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
    let notes: Vec<String> = plan
        .notes()
        .iter()
        .map(|note| note.clone().into_diagnostic().to_string())
        .collect();
    assert_eq!(
        notes,
        [
            "error [spec] specs/changes/other/deltas.md:5: SPEC131 REQ-ORD-002 is not in specs/orders/spec.md after the merge"
        ]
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

/// A source that counts what it is asked, so a bound on the work does not depend on the clock.
struct Counting {
    inner: Memory,
    operations: usize,
    bytes: usize,
}

impl SpecSource for Counting {
    fn list(&mut self, folder: &SafeRelPath, limit: usize) -> Result<Listing, SourceFailure> {
        self.operations += 1;
        self.inner.list(folder, limit)
    }
    fn read(&mut self, file: &SafeRelPath) -> Result<Contents, SourceFailure> {
        self.operations += 1;
        let contents = self.inner.read(file)?;
        self.bytes += match &contents {
            Contents::Text(text) => text.len(),
            Contents::Link
            | Contents::TooLarge
            | Contents::NotUtf8
            | Contents::NotRegular
            | Contents::Missing => 0,
        };
        Ok(contents)
    }
    fn look(&mut self, path: &SafeRelPath) -> Result<Presence, SourceFailure> {
        self.operations += 1;
        self.inner.look(path)
    }
}

/// A history that answers every question with the same text, and counts them.
struct Everywhere {
    text: String,
    asked: usize,
}

impl History for Everywhere {
    fn file_at(
        &mut self,
        _: &crate::spec::CommitId,
        _: &LivingFile,
    ) -> Result<AtCommit, HistoryFailure> {
        self.asked += 1;
        Ok(AtCommit::Text(self.text.clone()))
    }
}

/// What one run of `archive` cost in work that does not depend on the clock.
#[derive(Debug, Clone, Copy)]
struct Work {
    operations: usize,
    bytes: usize,
    asked: usize,
    /// The questions that `Recorded` answered, from memory or through the port.
    kept: usize,
}

/// A case of a growth law: the store, and the text every commit holds for the living spec.
struct Sized {
    store: Memory,
    history: String,
}

fn archive_it(case: &Sized) -> Result<(crate::spec::ArchivePlan, Work), ArchiveError> {
    let mut source = Counting {
        inner: case.store.clone(),
        operations: 0,
        bytes: 0,
    };
    let mut git = Everywhere {
        text: case.history.clone(),
        asked: 0,
    };
    let change: KebabName = change();
    tally::take();
    archive(&mut source, &mut git, &change, day()).map(|plan| {
        (
            plan,
            Work {
                operations: source.operations,
                bytes: source.bytes,
                asked: git.asked,
                kept: tally::take(),
            },
        )
    })
}

/// The shortest of five runs of the whole of `archive` over `case`, which must reach a plan.
#[expect(
    clippy::disallowed_methods,
    reason = "a test of a time bound reads the clock; the rules themselves never do"
)]
fn time_of(case: &Sized) -> Duration {
    (0..5)
        .map(|_| {
            let start = std::time::Instant::now();
            let result = archive_it(case);
            let spent = start.elapsed();
            assert!(result.is_ok(), "{:?}", result.err());
            spent
        })
        .min()
        .unwrap_or_default()
}

/// Four times the input costs at most five times the work the source is asked for and less than
/// eight times the time; a run of the clock is never counted below 50 ms, so that a load on the
/// machine does not fail a linear run. Both builds reach a plan.
fn linear(build: impl Fn(u32) -> Sized, size: u32) {
    let _one = super::one_timing_at_a_time();
    let (small, large) = (build(size), build(size.saturating_mul(4)));
    let work = |case: &Sized| {
        let result = archive_it(case);
        assert!(result.is_ok(), "{:?}", result.err());
        result.map(|(_, work)| work).ok()
    };
    let (small_work, large_work) = (work(&small).expect("a plan"), work(&large).expect("a plan"));
    assert_ne!(
        small_work.kept, 0,
        "the questions of `Recorded` are counted"
    );
    assert!(
        large_work.operations <= small_work.operations.saturating_mul(5)
            && large_work.bytes <= small_work.bytes.saturating_mul(5)
            && large_work.asked <= small_work.asked.saturating_mul(5)
            && large_work.kept <= small_work.kept.saturating_mul(5),
        "{small_work:?}, four times the input: {large_work:?}"
    );
    let floor = Duration::from_millis(50);
    let (fast, slow) = (time_of(&small).max(floor), time_of(&large));
    assert!(
        slow < fast * 8,
        "{size}: {fast:?}, four times that: {slow:?}"
    );
}

/// A living spec of `size` blocks: the first third is modified, the second removed, the rest kept,
/// and one block is added for each three, so the deltas grow with the blocks.
fn many_blocks(size: u32) -> Sized {
    let ids: Vec<u32> = (1..=size).collect();
    let spec = living(
        &ids.iter().map(|n| req(*n, "answer")).collect::<Vec<_>>(),
        "\n## Notes\n",
    );
    let third = size / 3;
    let span = usize::try_from(third).unwrap_or(0);
    let changed: Vec<String> = ids
        .iter()
        .take(span)
        .map(|n| modified_block(*n, COMMIT, "twice"))
        .collect();
    let gone: Vec<String> = ids
        .iter()
        .skip(span)
        .take(span)
        .map(|n| removed(*n, COMMIT))
        .collect();
    let added: Vec<String> = (0..third)
        .map(|n| req(size.saturating_add(10).saturating_add(n), "answer"))
        .collect();
    let touched: Vec<String> = ids
        .iter()
        .take(span * 2)
        .copied()
        .chain((0..third).map(|n| size.saturating_add(10).saturating_add(n)))
        .map(|n| format!("REQ-ORD-{n:03}"))
        .collect();
    let refs: Vec<&str> = touched.iter().map(String::as_str).collect();
    Sized {
        store: store(
            &spec,
            &deltas_md(&added, &changed, &gone),
            &design_md(&refs, ""),
        ),
        history: spec,
    }
}

#[test]
fn four_times_the_blocks_take_less_than_eight_times_the_time() {
    linear(many_blocks, 300);
}

/// `size` links into the change's folder, twenty to an ADDED block and ten to a line.
fn many_links(size: u32) -> Sized {
    let blocks: Vec<String> = (0..size.div_ceil(20))
        .map(|block| {
            let links = (0..20_u32).fold(String::new(), |text, n| {
                let end = if n % 10 == 9 { "\n" } else { " " };
                text + &format!("[l{n}](design.md#n{block}-{n}){end}")
            });
            req(10_u32.saturating_add(block), "answer").replacen(
                "Scenario:",
                &format!("See {links}\nScenario:"),
                1,
            )
        })
        .collect();
    let ids: Vec<String> = (0..size.div_ceil(20))
        .map(|block| format!("REQ-ORD-{:03}", 10_u32.saturating_add(block)))
        .collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let spec = living(&[req(1, "answer")], "");
    Sized {
        store: store(&spec, &deltas_md(&blocks, &[], &[]), &design_md(&refs, "")),
        history: spec,
    }
}

#[test]
fn four_times_the_links_take_less_than_eight_times_the_time() {
    linear(many_links, 2_000);
}

/// The prefix of the `n`th extra context: three letters.
fn prefix(n: u32) -> String {
    [n / 676, n / 26, n]
        .iter()
        .map(|digit| char::from(b'A'.saturating_add(u8::try_from(digit % 26).unwrap_or(0))))
        .collect()
}

const PAYMENTS_ROW: &str = "| payments | PAY | payments/spec.md | domain-expert |\n";

/// `size` contexts beside the two of the README, each listed in it, each with a spec of one
/// requirement; the change adds a requirement to every one of them.
fn many_contexts(size: u32) -> Sized {
    let rows = (0..size).fold(String::new(), |text, n| {
        let name = prefix(n).to_lowercase();
        text + &format!(
            "| ctx-{name} | {} | ctx-{name}/spec.md | domain-expert |\n",
            prefix(n)
        )
    });
    let readme = README.replace(PAYMENTS_ROW, &format!("{PAYMENTS_ROW}{rows}"));
    let spec = living(&[req(1, "answer")], "");
    let with_specs = (0..size).fold(
        store(&spec, "", "").put("specs/README.md", &readme),
        |store, n| {
            let (p, name) = (prefix(n), prefix(n).to_lowercase());
            store.put(
                &format!("specs/ctx-{name}/spec.md"),
                &format!(
                    "# ctx-{name} spec\n\n## Requirements\n\n{}",
                    req(1, "answer").replace("ORD", &p)
                ),
            )
        },
    );
    let added: Vec<String> = std::iter::once(req(4, "answer"))
        .chain((0..size).map(|n| req(2, "answer").replace("ORD", &prefix(n))))
        .collect();
    let ids: Vec<String> = std::iter::once("REQ-ORD-004".to_owned())
        .chain((0..size).map(|n| format!("REQ-{}-002", prefix(n))))
        .collect();
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    Sized {
        store: with_specs
            .put(DELTAS, &deltas_md(&added, &[], &[]))
            .put(super::archive::DESIGN, &design_md(&refs, "")),
        history: spec,
    }
}

#[test]
fn four_times_the_contexts_take_less_than_eight_times_the_time() {
    linear(many_contexts, 150);
}

/// `size` other open changes that each add one requirement.
fn many_open_changes(size: u32) -> Sized {
    let base = many_blocks(30);
    Sized {
        store: (0..size).fold(base.store, |store, other| {
            let n = 1_000_u32.saturating_add(other);
            store
                .put(
                    &format!("specs/changes/c{other}/proposal.md"),
                    &super::PROPOSAL.replace("refunds", &format!("c{other}")),
                )
                .put(
                    &format!("specs/changes/c{other}/deltas.md"),
                    &deltas_md(&[req(n, "answer")], &[], &[])
                        .replace("refunds", &format!("c{other}")),
                )
        }),
        history: base.history,
    }
}

#[test]
fn four_times_the_open_changes_take_less_than_eight_times_the_time() {
    linear(many_open_changes, 300);
}

/// Spec §9.6 "Archive" 3: the history is asked once for each pair of a file and a commit, up to the
/// cap of 64, whatever the number of blocks that name them.
#[test]
fn many_based_on_commits_up_to_the_cap_are_asked_once_each() {
    for commits in [16_u32, 64] {
        let ids: Vec<u32> = (1..=commits.saturating_mul(2)).collect();
        let spec = living(
            &ids.iter().map(|n| req(*n, "answer")).collect::<Vec<_>>(),
            "",
        );
        let changed: Vec<String> = ids
            .iter()
            .map(|n| modified_block(*n, &format!("{:040x}", n % commits + 1), "twice"))
            .collect();
        let touched: Vec<String> = ids.iter().map(|n| format!("REQ-ORD-{n:03}")).collect();
        let refs: Vec<&str> = touched.iter().map(String::as_str).collect();
        let case = Sized {
            store: store(&spec, &deltas_md(&[], &changed, &[]), &design_md(&refs, "")),
            history: spec,
        };
        let (_, work) = archive_it(&case).expect("a plan");
        assert_eq!(work.asked, usize::try_from(commits).unwrap_or(0));
    }
}

/// An ADDED block whose fenced code block holds `size` lines: the plan, with a patch of that many
/// lines.
fn long_patch(size: u32) -> Sized {
    let lines = (0..size).fold(String::new(), |text, _| text + "x\n");
    let block =
        req(4, "answer").replacen("Scenario:", &format!("```text\n{lines}```\n\nScenario:"), 1);
    let spec = living(&[req(1, "answer")], "");
    Sized {
        store: store(
            &spec,
            &deltas_md(&[block], &[], &[]),
            &design_md(&["REQ-ORD-004"], ""),
        ),
        history: spec,
    }
}

#[expect(
    clippy::disallowed_methods,
    reason = "a test of a time bound reads the clock; the rules themselves never do"
)]
fn patch_time(case: &Sized) -> Duration {
    let (plan, _) = archive_it(case).expect("a plan");
    (0..5)
        .map(|_| {
            let start = std::time::Instant::now();
            let patch = plan.patch();
            let spent = start.elapsed();
            assert!(patch.len() > plan.files().len());
            spent
        })
        .min()
        .unwrap_or_default()
}

/// Spec §9.6 "Archive": the patch is written in one buffer, so four times the lines cost less than
/// eight times the time (the patch of 300,000 lines once cost about 135 GB of copying).
#[test]
fn four_times_the_lines_of_the_patch_take_less_than_eight_times_the_time() {
    let _one = super::one_timing_at_a_time();
    let (small, large) = (long_patch(40_000), long_patch(160_000));
    let (fast, slow) = (
        patch_time(&small).max(Duration::from_millis(50)),
        patch_time(&large),
    );
    assert!(slow < fast * 8, "{fast:?}, four times the lines: {slow:?}");
    let (plan, _) = archive_it(&large).expect("a plan");
    assert_eq!(
        plan.patch().lines().filter(|line| *line == "+x").count(),
        160_000
    );
}

// ---- more laws ----

/// Spec §9.6 "Archive" 5 and "Elements": a removed element id stays used, because the archive folder
/// keeps the design, so a later change that adds it is SPEC182, as a removed requirement is SPEC112.
#[test]
fn a_removed_element_id_stays_used_and_a_later_change_that_adds_it_is_spec182() {
    let design = format!(
        "# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-002\n\n## Architecture REMOVED\n\n### ARC-ORD-001 Order store\nBased on: {COMMIT}\n\nReason: gone\n"
    );
    let before = clean().put(DESIGN, &design);
    let mut git = Git::default().with(COMMIT, ARCH, &text_of(&before, ARCH));
    let plan = plan_ok(&before, &mut git);
    assert!(!after_of(&plan, ARCH).contains("ARC-ORD-001"));
    assert_eq!(
        plan.folder().files().get("design.md").map(String::as_str),
        Some(design.as_str())
    );
    let again = "# again design\n\n## Test strategy\nAddresses: REQ-ORD-009\n\n## Architecture ADDED\n\n### ARC-ORD-001 Again\nText.\n";
    let after = applied(&before, &plan)
        .put(
            "specs/changes/again/proposal.md",
            &super::PROPOSAL.replace("refunds", "again"),
        )
        .put(
            "specs/changes/again/deltas.md",
            &deltas_md(&[req(9, "answer")], &[], &[]).replace("refunds", "again"),
        )
        .put("specs/changes/again/design.md", again);
    let found = found(&after);
    assert!(
        found
            .iter()
            .any(|line| line.starts_with("specs/changes/again/design.md:")
                && line.ends_with(" SPEC182")),
        "{found:?}"
    );
}

/// The files of an open change `other` that modifies REQ-ORD-002 against `COMMIT`.
fn other_modifies(store: Memory) -> Memory {
    store
        .put(
            "specs/changes/other/proposal.md",
            &super::PROPOSAL.replace("refunds", "other"),
        )
        .put(
            "specs/changes/other/deltas.md",
            &deltas_md(&[], &[modified(2, COMMIT, "answer thrice")], &[])
                .replace("refunds", "other"),
        )
        .put(
            "specs/changes/other/design.md",
            &design_md(&["REQ-ORD-002"], "").replace("refunds", "other"),
        )
}

/// Spec §9.6 "Archive" 6 (two open changes): when the first only modifies a requirement that the
/// second modifies too, the first has no note and the store after it lints clean, and the second's
/// plan on that store is SPEC301.
#[test]
fn two_changes_that_modify_one_requirement_give_no_note_and_the_second_a_conflict() {
    let spec = living(&[req(1, "answer"), req(2, "answer")], "");
    let before = other_modifies(store(
        &spec,
        &deltas_md(&[], &[modified(2, COMMIT, "answer twice")], &[]),
        &design_md(&["REQ-ORD-002"], ""),
    ));
    let first = plan_for(
        &before,
        &mut Git::default().with(COMMIT, SPEC, &spec),
        &kebab("refunds"),
    )
    .expect("a plan");
    assert_eq!(first.notes(), []);
    let after = applied(&before, &first);
    assert_eq!(found(&after), Vec::<String>::new());
    let second = plan_for(
        &after,
        &mut Git::default().with(COMMIT, SPEC, &spec),
        &kebab("other"),
    );
    assert_eq!(
        printed(&second),
        [
            "error [spec] specs/changes/other/deltas.md:5: SPEC301 REQ-ORD-002 changed in specs/orders/spec.md after its Based on commit; rebase the delta"
        ]
    );
}

/// Spec §9.6 "Archive" (one step at a time): a change with a conflict and an error that only the
/// merged store shows reports the conflict alone.
#[test]
fn a_conflict_and_a_merged_store_error_report_only_the_conflict() {
    let deltas = format!(
        "# refunds deltas\n\n## REMOVED\n\n### REQ-ORD-001 Order total\nBased on: {COMMIT}\n\nReason: gone\n"
    );
    let design = format!(
        "# refunds design\n\n## Architecture REMOVED\n\n### ARC-ORD-001 Order store\nBased on: {COMMIT}\n\nReason: gone\n"
    );
    let before = clean()
        .put(super::archive::DELTAS, &deltas)
        .put(DESIGN, &design);
    let then = text_of(&before, SPEC).replace("send a receipt", "send two receipts");
    let mut git =
        Git::default()
            .with(COMMIT, SPEC, &then)
            .with(COMMIT, ARCH, &text_of(&before, ARCH));
    let result = plan(&before, &mut git);
    assert_eq!(
        printed(&result),
        [
            "error [spec] specs/changes/refunds/deltas.md:5: SPEC301 REQ-ORD-001 changed in specs/orders/spec.md after its Based on commit; rebase the delta"
        ]
    );
}

/// An architecture of `count` elements (the first is always kept), with `post` after its section.
fn architecture(count: u32, body: impl Fn(u32) -> String) -> String {
    let blocks: Vec<String> = (1..=count).map(body).collect();
    format!(
        "# orders architecture\n\n## Elements\n\n{}\n## Notes\n\nProse.\n",
        blocks.join("\n")
    )
}

fn element(n: u32, text: &str) -> String {
    format!("### ARC-ORD-{n:03} Part {n}\n{text}\n")
}

proptest! {
    /// Spec §9.6 "Archive" 4 and 6 for elements: every byte outside the touched spans of an
    /// architecture stays, and the store after the merge lints clean.
    #[test]
    fn architectures_merge_byte_for_byte_and_lint_clean(ops in ops(), added in 0_u32..3) {
        let count = u32::try_from(ops.len()).unwrap_or(0).saturating_add(1);
        let op_of = |n: u32| n.checked_sub(2).and_then(|at| ops.get(usize::try_from(at).unwrap_or(0)).copied()).unwrap_or(Op::Keep);
        prop_assume!(ops.iter().any(|op| *op != Op::Keep) || added > 0);
        let living = architecture(count, |n| element(n, "Old."));
        let new_ids: Vec<u32> = (0..added).map(|n| 100_u32.saturating_add(n)).collect();
        let section = |name: &str, blocks: Vec<String>| {
            if blocks.is_empty() { String::new() } else { format!("## Architecture {name}\n\n{}\n", blocks.join("\n")) }
        };
        let adds = section("ADDED", new_ids.iter().map(|n| element(*n, "New.")).collect());
        let mods = section("MODIFIED", (2..=count).filter(|n| op_of(*n) == Op::Modify).map(|n| format!("### ARC-ORD-{n:03} Part {n}\nBased on: {COMMIT}\n\nNewer.\n\nWas: Old.\n")).collect());
        let gone = section("REMOVED", (2..=count).filter(|n| op_of(*n) == Op::Remove).map(|n| format!("### ARC-ORD-{n:03} Part {n}\nBased on: {COMMIT}\n\nReason: gone\n")).collect());
        let design = format!("# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-005\n\n{adds}{mods}{gone}");
        let before = store(&super::archive::living(&[req(1, "answer")], ""), &deltas_md(&[req(5, "answer")], &[], &[]), &design).put(ARCH, &living);
        let mut git = Git::default().with(COMMIT, ARCH, &living);
        let plan = plan(&before, &mut git).expect("a plan");
        let kept: Vec<String> = (1..=count)
            .filter(|n| op_of(*n) != Op::Remove)
            .map(|n| element(n, if op_of(n) == Op::Modify { "Newer." } else { "Old." }))
            .chain(new_ids.iter().map(|n| element(*n, "New.")))
            .collect();
        let expected = format!("# orders architecture\n\n## Elements\n\n{}\n## Notes\n\nProse.\n", kept.join("\n"));
        prop_assert_eq!(after_of(&plan, ARCH), expected);
        prop_assert_eq!(found(&applied(&before, &plan)), Vec::<String>::new());
    }
}
