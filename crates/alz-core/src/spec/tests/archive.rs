//! Tests of the pure archive plan from spec §9.6 "Archive" (decision-60; TASK-185.3.1), over an
//! in-memory store and an in-memory history. Each rule of the archive catalogue has a test built
//! from its example, and each law of the merge one of its own.

use std::collections::BTreeMap;

use super::{Memory, Node, PAYMENTS, PROPOSAL, README, clean};
use crate::calendar::UtcDay;
use crate::spec::{
    ArchiveError, ArchivePlan, AtCommit, History, HistoryFailure, KebabName, LivingFile, Why,
    archive,
};

pub(super) const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";
pub(super) const OTHER: &str = "89abcdef0123456789abcdef0123456789abcdef";
pub(super) const SPEC: &str = "specs/orders/spec.md";
pub(super) const ARCH: &str = "specs/orders/architecture.md";
pub(super) const DELTAS: &str = "specs/changes/refunds/deltas.md";
pub(super) const DESIGN: &str = "specs/changes/refunds/design.md";

/// 2027-01-15, the day of the catalogue's examples.
pub(super) fn day() -> UtcDay {
    UtcDay::from_unix_seconds(1_800_000_000).expect("a day")
}

pub(super) fn change() -> KebabName {
    KebabName::try_from("refunds").expect("a kebab name")
}

/// A history held in memory, which counts what it is asked.
#[derive(Debug, Default, Clone)]
pub(super) struct Git {
    files: BTreeMap<(String, String), AtCommit>,
    pub(super) asked: Vec<(String, String)>,
    failure: Option<HistoryFailure>,
}

impl Git {
    /// The living file `path` read as `text` at `commit`.
    pub(super) fn with(mut self, commit: &str, path: &str, text: &str) -> Self {
        self.files.insert(
            (commit.to_owned(), path.to_owned()),
            AtCommit::Text(text.to_owned()),
        );
        self
    }

    pub(super) fn without(mut self, commit: &str, path: &str, why: Why) -> Self {
        self.files.insert(
            (commit.to_owned(), path.to_owned()),
            AtCommit::Unavailable(why),
        );
        self
    }

    pub(super) fn failing(mut self, failure: HistoryFailure) -> Self {
        self.failure = Some(failure);
        self
    }
}

impl History for Git {
    fn file_at(
        &mut self,
        commit: &crate::spec::CommitId,
        file: &LivingFile,
    ) -> Result<AtCommit, HistoryFailure> {
        self.asked
            .push((commit.as_str().to_owned(), file.path_text()));
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        Ok(self
            .files
            .get(&(commit.as_str().to_owned(), file.path_text()))
            .cloned()
            .unwrap_or(AtCommit::Unavailable(Why::ExitedWithError)))
    }
}

/// A requirement block of a living spec: no trailing blank line.
pub(super) fn req(n: u32, answer: &str) -> String {
    format!(
        "### REQ-ORD-{n:03} Item {n}\nWhen item {n} is requested, the system shall {answer}.\n\nScenario: Item {n} (REQ-ORD-{n:03})\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n"
    )
}

/// The MODIFIED delta of requirement `n`: its `Based on:` and `Was:` lines and its new text.
pub(super) fn modified(n: u32, commit: &str, answer: &str) -> String {
    format!(
        "### REQ-ORD-{n:03} Item {n}\nBased on: {commit}\n\nWhen item {n} is requested, the system shall {answer}.\n\nWas: something else\n\nScenario: Item {n} (REQ-ORD-{n:03})\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n"
    )
}

pub(super) fn removed(n: u32, commit: &str) -> String {
    format!("### REQ-ORD-{n:03} Item {n}\nBased on: {commit}\n\nReason: no longer needed\n")
}

/// The living `specs/orders/spec.md` with `blocks` (each ending in a line feed) separated by a blank
/// line, and `after` after the section.
pub(super) fn living(blocks: &[String], after: &str) -> String {
    format!(
        "# orders spec\n\n## Requirements\n\n{}{after}",
        blocks.join("\n")
    )
}

/// A `deltas.md` from the three sections, each a list of blocks that end in a line feed.
pub(super) fn deltas_md(added: &[String], changed: &[String], gone: &[String]) -> String {
    [("ADDED", added), ("MODIFIED", changed), ("REMOVED", gone)]
        .iter()
        .filter(|(_, blocks)| !blocks.is_empty())
        .fold("# refunds deltas\n".to_owned(), |text, (name, blocks)| {
            format!("{text}\n## {name}\n\n{}", blocks.join("\n"))
        })
}

/// A `design.md` whose test strategy addresses `ids`, and `sections` after it.
pub(super) fn design_md(ids: &[&str], sections: &str) -> String {
    format!(
        "# refunds design\n\n## Test strategy\nAddresses: {}\n\n{sections}",
        ids.join(", ")
    )
}

/// A store with the README, the two living specs of the tests, the change's proposal and the given
/// living spec of orders, deltas and design.
pub(super) fn store(spec: &str, deltas: &str, design: &str) -> Memory {
    Memory::default()
        .put("specs/README.md", README)
        .put(SPEC, spec)
        .put("specs/payments/spec.md", PAYMENTS)
        .put("specs/changes/refunds/proposal.md", PROPOSAL)
        .put(DELTAS, deltas)
        .put(DESIGN, design)
}

/// The text of a file of the store.
pub(super) fn text_of(store: &Memory, path: &str) -> String {
    match store.nodes.get(path) {
        Some(Node::File(text)) => text.clone(),
        Some(Node::Link | Node::TooLarge | Node::NotUtf8) | None => panic!("no text at {path}"),
    }
}

pub(super) fn plan(store: &Memory, git: &mut Git) -> Result<ArchivePlan, ArchiveError> {
    plan_for(store, git, &change())
}

/// A kebab name.
pub(super) fn kebab(name: &str) -> KebabName {
    KebabName::try_from(name).expect("a kebab name")
}

/// The plan of the open change `change`.
pub(super) fn plan_for(
    store: &Memory,
    git: &mut Git,
    change: &KebabName,
) -> Result<ArchivePlan, ArchiveError> {
    let mut source = store.clone();
    archive(&mut source, git, change, day())
}

/// The plan of a store whose history holds what it is asked.
pub(super) fn plan_ok(store: &Memory, git: &mut Git) -> ArchivePlan {
    plan(store, git).expect("a plan")
}

/// The printed findings of a refusal: `path[:line] rule`.
pub(super) fn refusal(result: &Result<ArchivePlan, ArchiveError>) -> Vec<String> {
    match result {
        Err(ArchiveError::Refused(findings)) => findings
            .iter()
            .map(|finding| match finding.line() {
                Some(line) => format!("{}:{} {}", finding.path(), line, finding.rule().as_str()),
                None => format!("{} {}", finding.path(), finding.rule().as_str()),
            })
            .collect(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

pub(super) fn printed(result: &Result<ArchivePlan, ArchiveError>) -> Vec<String> {
    match result {
        Err(ArchiveError::Refused(findings)) => findings
            .iter()
            .map(|finding| finding.clone().into_diagnostic().to_string())
            .collect(),
        other => panic!("expected a refusal, got {other:?}"),
    }
}

pub(super) fn after_of(plan: &ArchivePlan, path: &str) -> String {
    let Some(found) = plan
        .files()
        .iter()
        .find(|file| file.file().path_text() == path)
    else {
        panic!("no file {path} in the plan")
    };
    found.after().to_owned()
}

pub(super) fn design_only_prose(ids: &[&str]) -> String {
    design_md(ids, "")
}

// ---- the merge, byte for byte ----

/// Spec §9.6 "Archive" 4: an ADDED block goes after the last line that is not blank of the last
/// section, and the blank lines before the next heading stay after it.
#[test]
fn an_added_block_goes_after_the_last_non_blank_line_of_the_last_requirements_section() {
    let spec = living(
        &[req(1, "answer"), req(2, "answer")],
        "\n## Notes\n\nSome prose.\n",
    );
    let store = store(
        &spec,
        &deltas_md(&[req(4, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-004"]),
    );
    let plan = plan_ok(&store, &mut Git::default());
    let expected = living(
        &[req(1, "answer"), req(2, "answer"), req(4, "answer")],
        "\n## Notes\n\nSome prose.\n",
    );
    assert_eq!(after_of(&plan, SPEC), expected);
    assert_eq!(plan.files().len(), 1);
    assert_eq!(plan.target().as_str(), "2027-01-15-refunds");
}

/// Spec §9.6 "Archive" 4: the blocks of several ADDED deltas keep the order of the deltas.
#[test]
fn several_added_blocks_keep_the_order_of_the_deltas() {
    let spec = living(&[req(1, "answer")], "");
    let store = store(
        &spec,
        &deltas_md(&[req(9, "answer"), req(4, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-004", "REQ-ORD-009"]),
    );
    let plan = plan_ok(&store, &mut Git::default());
    assert_eq!(
        after_of(&plan, SPEC),
        living(&[req(1, "answer"), req(9, "answer"), req(4, "answer")], "")
    );
}

/// Spec §9.6 "Archive" 4: a MODIFIED block is replaced in place, the blank lines after its old
/// content stay, and its `Based on:` and `Was:` lines are gone.
#[test]
fn a_modified_block_is_replaced_in_place_without_its_based_on_and_was_lines() {
    let spec = living(&[req(1, "answer"), req(2, "answer"), req(3, "answer")], "");
    let store = store(
        &spec,
        &deltas_md(&[], &[modified(2, COMMIT, "answer twice")], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    let mut git = Git::default().with(COMMIT, SPEC, &spec);
    let plan = plan_ok(&store, &mut git);
    assert_eq!(
        after_of(&plan, SPEC),
        living(
            &[req(1, "answer"), req(2, "answer twice"), req(3, "answer")],
            ""
        )
    );
    assert_eq!(git.asked, [(COMMIT.to_owned(), SPEC.to_owned())]);
}

/// Spec §9.6 "Archive" 4: the span of a REMOVED block goes, the blank lines after its content
/// included.
#[test]
fn a_removed_block_goes_with_the_blank_lines_after_its_content() {
    let spec = living(
        &[req(1, "answer"), req(2, "answer"), req(3, "answer")],
        "\n## Notes\n",
    );
    let store = store(
        &spec,
        &deltas_md(&[], &[], &[removed(2, COMMIT)]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    let plan = plan_ok(&store, &mut Git::default().with(COMMIT, SPEC, &spec));
    assert_eq!(
        after_of(&plan, SPEC),
        living(&[req(1, "answer"), req(3, "answer")], "\n## Notes\n")
    );
}

/// Spec §9.6 "Archive" 4: a context without `spec.md` gets one for its first ADDED requirement.
#[test]
fn a_context_without_a_spec_gets_one_for_its_first_added_requirement() {
    let store = store(
        "unused",
        &deltas_md(&[req(1, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-001"]),
    )
    .without(SPEC)
    .put("specs/orders/.gitkeep", "");
    let plan = plan_ok(&store, &mut Git::default());
    assert_eq!(
        after_of(&plan, SPEC),
        format!("# orders spec\n\n## Requirements\n\n{}", req(1, "answer"))
    );
    assert_eq!(plan.files().first().and_then(|file| file.before()), None);
}

/// Spec §9.6 "Archive" 4: a file without the heading gets a blank line, the heading and the blocks
/// at its end, and a file that does not end with a line feed gets one first.
#[test]
fn a_spec_without_the_requirements_heading_gets_it_at_its_end() {
    let store = store(
        "# orders spec\n\nProse with no final line feed",
        &deltas_md(&[req(1, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-001"]),
    );
    let plan = plan_ok(&store, &mut Git::default());
    assert_eq!(
        after_of(&plan, SPEC),
        format!(
            "# orders spec\n\nProse with no final line feed\n\n## Requirements\n\n{}",
            req(1, "answer")
        )
    );
}

/// Spec §9.6 "Archive" 4: a section that holds no block gets the block after its heading, and the
/// blank lines of the section stay after it.
#[test]
fn an_empty_requirements_section_gets_the_block_after_its_heading() {
    let store = store(
        "# orders spec\n\n## Requirements\n\n## Notes\n",
        &deltas_md(&[req(1, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-001"]),
    );
    let plan = plan_ok(&store, &mut Git::default());
    assert_eq!(
        after_of(&plan, SPEC),
        format!(
            "# orders spec\n\n## Requirements\n\n{}\n## Notes\n",
            req(1, "answer")
        )
    );
}

/// Spec §9.6 "Archive" 4: a file whose last line has no line feed gets one before the block, and
/// every line end archive adds is a line feed; the lines of a block keep their own bytes.
#[test]
fn a_last_line_without_a_line_feed_gets_one_and_the_lines_of_a_block_keep_their_carriage_returns() {
    let crlf_block = req(2, "answer").replace('\n', "\r\n");
    let spec = living(&[req(1, "answer")], "").trim_end().to_owned();
    let store = store(
        &spec,
        &deltas_md(std::slice::from_ref(&crlf_block), &[], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    let plan = plan_ok(&store, &mut Git::default());
    let expected = format!("{spec}\n\n{crlf_block}");
    assert_eq!(after_of(&plan, SPEC), expected);
}

/// Spec §9.6 "Archive" 4: a MODIFIED delta whose text equals the old content leaves the file as it
/// was, also when a `Was:` line ends the delta block.
#[test]
fn a_modified_delta_equal_to_the_old_content_leaves_the_file_byte_identical() {
    let spec = living(&[req(1, "answer"), req(2, "answer")], "\n## Notes\n");
    let delta = format!("{}\nWas: something else\n", req(2, "answer")).replace(
        "### REQ-ORD-002 Item 2\n",
        &format!("### REQ-ORD-002 Item 2\nBased on: {COMMIT}\n\n"),
    );
    let store = store(
        &spec,
        &deltas_md(&[], &[delta], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    let plan = plan_ok(&store, &mut Git::default().with(COMMIT, SPEC, &spec));
    assert!(plan.files().is_empty(), "{:?}", plan.files());
}

// ---- the rules of the catalogue ----

/// SPEC301: a requirement that changed after its `Based on` commit is a conflict, at its delta heading.
#[test]
fn spec301_a_requirement_changed_after_its_based_on_commit_refuses_at_the_delta_heading() {
    let now = living(&[req(1, "answer"), req(2, "answer now")], "");
    let then = living(&[req(1, "answer"), req(2, "answer then")], "");
    let store = store(
        &now,
        &deltas_md(&[], &[modified(2, COMMIT, "answer twice")], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    let result = plan(&store, &mut Git::default().with(COMMIT, SPEC, &then));
    assert_eq!(
        refusal(&result),
        ["specs/changes/refunds/deltas.md:5 SPEC301"]
    );
    assert_eq!(
        printed(&result),
        [
            "error [spec] specs/changes/refunds/deltas.md:5: SPEC301 REQ-ORD-002 changed in specs/orders/spec.md after its Based on commit; rebase the delta"
        ]
    );
}

/// Spec §9.6 "Archive" 3: a block that the commit did not hold is a conflict; the comparison ignores
/// line ends and trailing blank lines.
#[test]
fn a_block_missing_at_the_commit_is_a_conflict_and_line_ends_do_not_matter() {
    let now = living(&[req(2, "answer")], "");
    let crlf = now.replace('\n', "\r\n");
    let store = store(
        &now,
        &deltas_md(&[], &[modified(2, COMMIT, "answer twice")], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    assert!(plan(&store, &mut Git::default().with(COMMIT, SPEC, &crlf)).is_ok());
    let empty = living(&[], "");
    let result = plan(&store, &mut Git::default().with(COMMIT, SPEC, &empty));
    assert_eq!(
        refusal(&result),
        ["specs/changes/refunds/deltas.md:5 SPEC301"]
    );
}

/// SPEC302: when git cannot give the file at the commit, the finding is at the `Based on` line.
#[test]
fn spec302_a_file_git_cannot_give_refuses_at_the_based_on_line() {
    let spec = living(&[req(2, "answer")], "");
    let store = store(
        &spec,
        &deltas_md(&[], &[modified(2, COMMIT, "answer twice")], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    for why in [Why::ExitedWithError, Why::TooLarge, Why::NotUtf8] {
        let result = plan(&store, &mut Git::default().without(COMMIT, SPEC, why));
        assert_eq!(
            refusal(&result),
            ["specs/changes/refunds/deltas.md:6 SPEC302"]
        );
        assert_eq!(
            printed(&result),
            [
                "error [spec] specs/changes/refunds/deltas.md:6: SPEC302 git cannot read specs/orders/spec.md at the Based on commit"
            ]
        );
    }
}

/// SPEC303: an archive folder of the same name refuses, and the history is not asked.
#[test]
fn spec303_an_existing_archive_folder_refuses_before_any_history_read() {
    let spec = living(&[req(2, "answer")], "");
    let store = store(
        &spec,
        &deltas_md(&[], &[modified(2, COMMIT, "answer twice")], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    )
    .put("specs/archive/2027-01-15-refunds/deltas.md", "x");
    let mut git = Git::default().with(COMMIT, SPEC, &spec);
    let result = plan(&store, &mut git);
    assert_eq!(
        refusal(&result),
        ["specs/archive/2027-01-15-refunds/ SPEC303"]
    );
    assert_eq!(
        printed(&result),
        [
            "error [spec] specs/archive/2027-01-15-refunds/: SPEC303 the archive folder exists already"
        ]
    );
    assert_eq!(git.asked, []);
}

/// Spec §9.6 "Archive" 1: a change that is not open is a usage error, not a refusal.
#[test]
fn a_change_that_is_not_open_is_no_such_change() {
    let store = store(
        &living(&[req(2, "answer")], ""),
        &deltas_md(&[req(3, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-003"]),
    );
    let mut source = store;
    let other = KebabName::try_from("missing").expect("name");
    let result = archive(&mut source, &mut Git::default(), &other, day());
    assert!(
        matches!(result, Err(ArchiveError::NoSuchChange(_))),
        "{result:?}"
    );
}

/// Spec §9.6 "Archive" 3: a history that cannot be read at all is an error of its own.
#[test]
fn a_history_that_cannot_be_read_at_all_is_a_history_error() {
    let spec = living(&[req(2, "answer")], "");
    let store = store(
        &spec,
        &deltas_md(&[], &[modified(2, COMMIT, "answer twice")], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    let result = plan(
        &store,
        &mut Git::default().failing(HistoryFailure::NotARepository),
    );
    assert!(
        matches!(
            result,
            Err(ArchiveError::History(HistoryFailure::NotARepository))
        ),
        "{result:?}"
    );
}

/// Spec §9.6 "Archive": a change that only adds never asks the history.
#[test]
fn an_add_only_change_never_asks_the_history() {
    let store = store(
        &living(&[req(1, "answer")], ""),
        &deltas_md(&[req(4, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-004"]),
    );
    let mut git = Git::default();
    plan_ok(&store, &mut git);
    assert_eq!(git.asked, []);
}

/// Spec §9.6 "Archive" 3: the history is asked once for each pair of a file and a commit.
#[test]
fn the_history_is_asked_once_for_each_pair_of_a_file_and_a_commit() {
    let spec = living(&[req(1, "answer"), req(2, "answer"), req(3, "answer")], "");
    let store = store(
        &spec,
        &deltas_md(
            &[],
            &[
                modified(1, COMMIT, "a"),
                modified(2, COMMIT, "b"),
                modified(3, OTHER, "c"),
            ],
            &[],
        ),
        &design_only_prose(&["REQ-ORD-001", "REQ-ORD-002", "REQ-ORD-003"]),
    );
    let mut git = Git::default()
        .with(COMMIT, SPEC, &spec)
        .with(OTHER, SPEC, &spec);
    plan_ok(&store, &mut git);
    assert_eq!(
        git.asked,
        [
            (COMMIT.to_owned(), SPEC.to_owned()),
            (OTHER.to_owned(), SPEC.to_owned())
        ]
    );
}

/// SPEC306: more than 64 distinct pairs refuse at the delta that needs the 65th, before any read.
#[test]
fn spec306_more_than_sixty_four_pairs_refuse_before_any_history_read() {
    let spec = living(&(1..=65).map(|n| req(n, "answer")).collect::<Vec<_>>(), "");
    let commits: Vec<String> = (1..=65_u32).map(|n| format!("{n:040x}")).collect();
    let changed: Vec<String> = (1..=65_u32)
        .zip(&commits)
        .map(|(n, commit)| modified(n, commit, "other"))
        .collect();
    let ids: Vec<String> = (1..=65).map(|n| format!("REQ-ORD-{n:03}")).collect();
    let id_refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    let store = store(
        &spec,
        &deltas_md(&[], &changed, &[]),
        &design_only_prose(&id_refs),
    );
    let mut git = Git::default();
    let result = plan(&store, &mut git);
    let found = refusal(&result);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found
            .iter()
            .all(|line| line.starts_with("specs/changes/refunds/deltas.md:")
                && line.ends_with("SPEC306")),
        "{found:?}"
    );
    assert_eq!(git.asked, []);
}

/// SPEC304: an element of the living architecture that changed after the design's `Based on`
/// commit is a conflict, at the design's heading.
#[test]
fn spec304_an_element_changed_after_its_based_on_commit_refuses_at_the_design_heading() {
    let element = |text: &str| format!("### ARC-ORD-001 Ledger\n{text}\n");
    let now = format!(
        "# orders architecture\n\n## Elements\n\n{}",
        element("The ledger now.")
    );
    let then = format!(
        "# orders architecture\n\n## Elements\n\n{}",
        element("The ledger then.")
    );
    let design = format!(
        "# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-005\n\n## Architecture MODIFIED\n\n### ARC-ORD-001 Ledger\nBased on: {COMMIT}\n\nThe ledger soon.\n\nWas: the ledger now.\n"
    );
    let store = store(
        &living(&[req(1, "answer")], ""),
        &deltas_md(&[req(5, "answer")], &[], &[]),
        &design,
    )
    .put(ARCH, &now);
    let result = plan(&store, &mut Git::default().with(COMMIT, ARCH, &then));
    assert_eq!(
        printed(&result),
        [
            "error [spec] specs/changes/refunds/design.md:8: SPEC304 ARC-ORD-001 changed in specs/orders/architecture.md after its Based on commit; rebase the design"
        ]
    );
}

/// Spec §9.6 "Archive": a refusal has the findings of one step only, in order.
#[test]
fn a_refusal_holds_the_findings_of_one_step_only() {
    let spec = living(&[req(2, "answer now")], "");
    let then = living(&[req(2, "answer then")], "");
    let store = store(
        &spec,
        &deltas_md(&[], &[modified(2, COMMIT, "twice")], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    )
    .put("specs/archive/2027-01-15-refunds/deltas.md", "x");
    let result = plan(&store, &mut Git::default().with(COMMIT, SPEC, &then));
    let found = refusal(&result);
    assert!(
        found.iter().all(|line| line.ends_with("SPEC303")),
        "{found:?}"
    );
}

// ---- the whole plan of the clean store ----

/// The clean store's change adds a requirement and an element: the plan changes both living files and
/// moves the change's folder, with its files byte for byte.
#[test]
fn the_clean_store_archives_into_two_changed_files_and_a_moved_folder() {
    let store = clean();
    let plan = plan_ok(&store, &mut Git::default());
    let paths: Vec<String> = plan
        .files()
        .iter()
        .map(|file| file.file().path_text())
        .collect();
    assert_eq!(paths, [ARCH, SPEC]);
    assert_eq!(plan.files_changed(), 2);
    assert_eq!(plan.notes(), []);
    let moved = plan.folder().files();
    for name in ["deltas.md", "design.md", "proposal.md"] {
        assert_eq!(
            moved.get(name).map(String::as_str),
            Some(text_of(&store, &format!("specs/changes/refunds/{name}")).as_str()),
            "{name}"
        );
    }
    assert!(plan.patch().ends_with(
        "rename from specs/changes/refunds/\nrename to specs/archive/2027-01-15-refunds/\n"
    ));
    assert!(plan.patch().contains("+### REQ-ORD-002 Refund total\n"));
}

/// The plan is a pure function of its inputs: the same store and history give the same bytes.
#[test]
fn the_same_inputs_give_a_byte_identical_plan() {
    let store = clean();
    assert_eq!(
        plan_ok(&store, &mut Git::default()),
        plan_ok(&store, &mut Git::default())
    );
}

/// Spec §9.6 "Archive" 4: the created architecture of a context that has none starts with its title.
#[test]
fn a_context_without_an_architecture_gets_one_for_its_first_added_element() {
    let store = clean().without(ARCH).replace(
        DESIGN,
        "### ARC-ORD-002 Refund ledger\nRecords each refund against its order.\nAddresses: REQ-ORD-001, REQ-ORD-002\n",
        "### ARC-ORD-002 Refund ledger\nRecords each refund against its order.\nAddresses: REQ-ORD-002\n",
    );
    let plan = plan_ok(&store, &mut Git::default());
    assert_eq!(
        after_of(&plan, ARCH),
        "# orders architecture\n\n## Elements\n\n### ARC-ORD-002 Refund ledger\nRecords each refund against its order.\nAddresses: REQ-ORD-002\n"
    );
}

/// Spec §9.6 "Archive" 6: a removed requirement that an intake file still names refuses after the
/// merge, at the intake file's own path and line, and the message says so.
#[test]
fn an_intake_file_that_names_a_removed_requirement_refuses_after_the_merge() {
    let deltas = format!(
        "# refunds deltas\n\n## REMOVED\n\n### REQ-ORD-001 Order total\nBased on: {COMMIT}\n\nReason: gone\n"
    );
    let design = format!(
        "# refunds design\n\n## Architecture REMOVED\n\n### ARC-ORD-001 Order store\nBased on: {COMMIT}\n\nReason: gone\n"
    );
    let store = clean().put(DELTAS, &deltas).put(DESIGN, &design);
    let mut git = Git::default()
        .with(COMMIT, SPEC, &text_of(&store, SPEC))
        .with(COMMIT, ARCH, &text_of(&store, ARCH));
    let result = plan(&store, &mut git);
    let found = refusal(&result);
    assert!(
        found.iter().all(|line| line.ends_with("SPEC144")
            && (line.starts_with("specs/orders/screens/order-detail.md:")
                || line.starts_with("specs/orders/sources/S-4.md:"))),
        "{found:?}"
    );
    assert!(
        printed(&result)
            .iter()
            .all(|line| line.ends_with("after the merge"))
    );
}

/// Spec §9.6 "Read limits": a merged file over 1 MiB refuses after the merge, at its living path.
#[test]
fn a_merged_file_over_one_mebibyte_refuses_after_the_merge() {
    let filler = format!("{}\n", "x".repeat(1_048_300));
    let spec = living(&[req(1, "answer")], &format!("\n## Notes\n\n{filler}"));
    let store = store(
        &spec,
        &deltas_md(&[req(4, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-004"]),
    );
    let result = plan(&store, &mut Git::default());
    let found = refusal(&result);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found
            .iter()
            .all(|line| line.starts_with("specs/orders/spec.md")),
        "{found:?}"
    );
    assert!(
        printed(&result)
            .iter()
            .all(|line| line.ends_with("after the merge"))
    );
}

// ---- SPEC305 ----

/// A block with a fence that it leaves open, for the end of its file.
fn open_fence_block(n: u32) -> String {
    format!("{}\n```text\nnever closed\n", req(n, "answer"))
}

/// SPEC305: an ADDED block that leaves a fence open at the end of the deltas file is refused, at the
/// living file, naming the block.
#[test]
fn spec305_an_added_block_that_leaves_a_fence_open_refuses_and_names_the_block() {
    let spec = living(&[req(1, "answer")], "\n## Notes\n\nProse.\n");
    let store = store(
        &spec,
        &deltas_md(&[open_fence_block(4)], &[], &[]),
        &design_only_prose(&["REQ-ORD-004"]),
    );
    let result = plan(&store, &mut Git::default());
    assert_eq!(refusal(&result), ["specs/orders/spec.md SPEC305"]);
    assert_eq!(
        printed(&result),
        [
            "error [spec] specs/orders/spec.md: SPEC305 REQ-ORD-004 does not read back where the merge puts it; a fenced code block may be left open"
        ]
    );
}

/// SPEC305: the same block at the end of a file, where no later heading is hidden, is refused too.
#[test]
fn spec305_an_added_block_that_ends_the_file_with_an_open_fence_is_refused_too() {
    let store = store(
        &living(&[req(1, "answer")], ""),
        &deltas_md(&[open_fence_block(4)], &[], &[]),
        &design_only_prose(&["REQ-ORD-004"]),
    );
    assert_eq!(
        refusal(&plan(&store, &mut Git::default())),
        ["specs/orders/spec.md SPEC305"]
    );
}

// ---- links ----

/// Spec §9.6 "Links": a link of a merged block into the change's own folder goes to the archive
/// path, and one into another living file is kept as the same file, relative to the new place.
#[test]
fn a_link_into_the_changes_own_folder_goes_to_the_archive_path() {
    let block = req(4, "answer").replacen(
        "Scenario:",
        "See [the design](design.md#notes), [the proposal](./proposal.md) and [the spec](../../orders/spec.md#x).\n\nScenario:",
        1,
    );
    let store = store(
        &living(&[req(1, "answer")], ""),
        &deltas_md(&[block], &[], &[]),
        &design_only_prose(&["REQ-ORD-004"]),
    );
    let after = after_of(&plan_ok(&store, &mut Git::default()), SPEC);
    assert!(
        after.contains(
            "See [the design](../archive/2027-01-15-refunds/design.md#notes), [the proposal](../archive/2027-01-15-refunds/proposal.md) and [the spec](spec.md#x)."
        ),
        "{after}"
    );
}

/// SPEC307: a link of a merged block into the folder of another open change refuses, at the link's
/// own line of the delta.
#[test]
fn spec307_a_link_into_another_open_change_refuses_at_its_line_in_the_delta() {
    let block = req(4, "answer").replacen(
        "Scenario:",
        "See [it](../other/proposal.md).\n\nScenario:",
        1,
    );
    let store = store(
        &living(&[req(1, "answer")], ""),
        &deltas_md(&[block], &[], &[]),
        &design_only_prose(&["REQ-ORD-004"]),
    )
    .put(
        "specs/changes/other/proposal.md",
        &PROPOSAL.replace("refunds", "other"),
    )
    .put(
        "specs/changes/other/deltas.md",
        &deltas_md(&[req(9, "answer")], &[], &[]).replace("refunds", "other"),
    );
    assert_eq!(
        printed(&plan(&store, &mut Git::default())),
        [
            "error [spec] specs/changes/refunds/deltas.md:8: SPEC307 the link names specs/changes/other/, the folder of another open change, which moves when that change is archived"
        ]
    );
}

/// SPEC112: an ADDED id that a living spec holds refuses in step 1, before any history read.
#[test]
fn spec112_an_added_id_that_is_used_refuses_before_any_history_read() {
    let store = store(
        &living(&[req(1, "answer"), req(2, "answer")], ""),
        &deltas_md(&[req(2, "answer")], &[modified(1, COMMIT, "twice")], &[]),
        &design_only_prose(&["REQ-ORD-001", "REQ-ORD-002"]),
    );
    let mut git = Git::default();
    let found = refusal(&plan(&store, &mut git));
    assert!(
        found.iter().all(|line| line.ends_with("SPEC112")),
        "{found:?}"
    );
    assert_eq!(git.asked, []);
}

/// SPEC131: a MODIFIED id that no living spec holds refuses in step 1, before any history read.
#[test]
fn spec131_a_modified_id_that_no_living_spec_holds_refuses_before_any_history_read() {
    let store = store(
        &living(&[req(1, "answer")], ""),
        &deltas_md(&[], &[modified(7, COMMIT, "twice")], &[]),
        &design_only_prose(&["REQ-ORD-007"]),
    );
    let mut git = Git::default();
    let found = refusal(&plan(&store, &mut git));
    assert!(
        found.iter().all(|line| line.ends_with("SPEC131")),
        "{found:?}"
    );
    assert_eq!(git.asked, []);
}

/// SPEC182: an ADDED element id that a living architecture holds refuses in step 1.
#[test]
fn spec182_an_added_element_id_that_is_used_refuses_before_any_history_read() {
    let design = "# refunds design\n\n## Test strategy\nAddresses: REQ-ORD-002\n\n## Architecture ADDED\n\n### ARC-ORD-001 Again\nText.\n";
    let store = clean().put(DESIGN, design);
    let mut git = Git::default();
    let found = refusal(&plan(&store, &mut git));
    assert!(
        found.iter().any(|line| line.ends_with("SPEC182")),
        "{found:?}"
    );
    assert_eq!(git.asked, []);
}

// ---- the patch ----

/// Spec §9.6 "Archive": the patch writes each control and format character as `\u{XXXX}` and each
/// backslash doubled, so a terminal escape, a CR, a right-to-left override and a NUL are all visible,
/// and a NUL in the first 8192 bytes does not turn the patch into "Binary file".
#[test]
fn the_patch_writes_control_and_format_characters_and_backslashes_out_and_a_nul_hides_nothing() {
    let spec = living(&[req(1, "answer"), req(2, "answer")], "");
    let hostile = format!(
        "### REQ-ORD-002 Item 2\nBased on: {COMMIT}\n\nWhen item 2 is requested, the system shall answer \u{1b}[31m red \u{202e} back\\slash \u{0}nul.\r\n\nWas: something else\n\nScenario: Item 2 (REQ-ORD-002)\n  Given a paid order\n  When the refund is approved\n  Then the total is refunded\n"
    );
    let store = store(
        &spec,
        &deltas_md(&[], &[hostile], &[]),
        &design_only_prose(&["REQ-ORD-002"]),
    );
    let plan = plan_ok(&store, &mut Git::default().with(COMMIT, SPEC, &spec));
    let expected = [
        "--- a/specs/orders/spec.md",
        "+++ b/specs/orders/spec.md",
        "@@ -11,7 +11,7 @@",
        "   Then the total is refunded",
        " ",
        " ### REQ-ORD-002 Item 2",
        "-When item 2 is requested, the system shall answer.",
        "+When item 2 is requested, the system shall answer \\u{001B}[31m red \\u{202E} back\\\\slash \\u{0000}nul.\\u{000D}",
        " ",
        " Scenario: Item 2 (REQ-ORD-002)",
        "   Given a paid order",
        "rename from specs/changes/refunds/",
        "rename to specs/archive/2027-01-15-refunds/",
        "",
    ]
    .join("\n");
    assert_eq!(plan.patch(), expected);
}

/// Spec §9.6 "Archive": a created file is compared with empty text, and a file without a last line
/// feed says so.
#[test]
fn a_created_file_is_all_added_lines_and_a_missing_last_line_feed_is_marked() {
    let store = store(
        "unused",
        &deltas_md(&[req(1, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-001"]),
    )
    .without(SPEC)
    .put("specs/orders/.gitkeep", "");
    let patch = plan_ok(&store, &mut Git::default()).patch();
    assert!(
        patch.starts_with("--- a/specs/orders/spec.md\n+++ b/specs/orders/spec.md\n@@ -0,0 +1,"),
        "{patch}"
    );
    assert!(
        patch.contains("\n+# orders spec\n+\n+## Requirements\n+\n+### REQ-ORD-001 Item 1\n"),
        "{patch}"
    );
    let spec = "# orders spec\n\nProse with no final line feed";
    let store = super::archive::store(
        spec,
        &deltas_md(&[req(1, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-001"]),
    );
    let patch = plan_ok(&store, &mut Git::default()).patch();
    assert!(patch.contains("-Prose with no final line feed\n\\ No newline at end of file\n+Prose with no final line feed\n"), "{patch}");
}

/// SPEC305, ids: a living spec whose last block leaves a fence open at the end of the file swallows an
/// ADDED block placed after it, so the block does not read back and is named.
#[test]
fn spec305_a_living_spec_with_a_fence_open_at_its_end_swallows_an_added_block() {
    let spec = format!("{}```text\nnever closed\n", living(&[req(1, "answer")], ""));
    let store = store(
        &spec,
        &deltas_md(&[req(4, "answer")], &[], &[]),
        &design_only_prose(&["REQ-ORD-004"]),
    );
    let result = plan(&store, &mut Git::default());
    assert_eq!(refusal(&result), ["specs/orders/spec.md SPEC305"]);
    assert!(
        printed(&result)
            .iter()
            .all(|line| line.contains("REQ-ORD-004")),
        "{:?}",
        printed(&result)
    );
}

// ---- the cap of SPEC306 ----

/// A change whose `count` MODIFIED requirements each need another commit of the spec, in
/// `deltas.md`, and the history that holds the spec at each of them.
fn pairs(count: u32) -> (Memory, Git, Vec<String>) {
    let ids: Vec<u32> = (1..=count).collect();
    let spec = living(
        &ids.iter().map(|n| req(*n, "answer")).collect::<Vec<_>>(),
        "",
    );
    let commits: Vec<String> = ids.iter().map(|n| format!("{n:040x}")).collect();
    let changed: Vec<String> = ids
        .iter()
        .zip(&commits)
        .map(|(n, commit)| modified(*n, commit, "twice"))
        .collect();
    let names: Vec<String> = ids.iter().map(|n| format!("REQ-ORD-{n:03}")).collect();
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    let git = commits
        .iter()
        .fold(Git::default(), |git, commit| git.with(commit, SPEC, &spec));
    (
        store(&spec, &deltas_md(&[], &changed, &[]), &design_md(&refs, "")),
        git,
        commits,
    )
}

/// The line of the `n`th (from 1) `Based on:` line of a file.
fn based_on_line(text: &str, n: usize) -> usize {
    text.lines()
        .enumerate()
        .filter(|(_, line)| line.starts_with("Based on:"))
        .nth(n.saturating_sub(1))
        .map_or(0, |(index, _)| index + 1)
}

/// SPEC306: 64 distinct pairs of a file and a commit pass, and the history is asked 64 times.
#[test]
fn spec306_sixty_four_pairs_pass_and_sixty_five_refuse_at_the_based_on_line_of_the_sixty_fifth() {
    let (store, mut git, _) = pairs(64);
    assert!(plan(&store, &mut git).is_ok());
    assert_eq!(git.asked.len(), 64);
    let (store, mut git, _) = pairs(65);
    let result = plan(&store, &mut git);
    let line = based_on_line(&text_of(&store, DELTAS), 65);
    assert_eq!(
        printed(&result),
        [format!(
            "error [spec] specs/changes/refunds/deltas.md:{line}: SPEC306 the change needs more than 64 reads of the history; rebase the deltas onto fewer commits"
        )]
    );
    assert_eq!(git.asked, []);
}

/// SPEC306: a pair first needed in `design.md`, after 64 in `deltas.md`, names `design.md`.
#[test]
fn spec306_a_pair_first_needed_in_design_md_names_design_md() {
    let (base, mut git, _) = pairs(64);
    let all: Vec<String> = (1..=64).map(|n| format!("REQ-ORD-{n:03}")).collect();
    let all = all.join(", ");
    let design = format!(
        "# refunds design\n\n## Test strategy\nAddresses: {all}\n\n## Architecture MODIFIED\n\n### ARC-ORD-001 Order store\nBased on: {OTHER}\n\nThe order store, changed.\nAddresses: REQ-ORD-064\n\nWas: the order store.\n"
    );
    let architecture = "# orders architecture\n\n## Elements\n\n### ARC-ORD-001 Order store\nThe order store.\nAddresses: REQ-ORD-001\n";
    let store = base.put(DESIGN, &design).put(ARCH, architecture);
    let result = plan(&store, &mut git);
    assert_eq!(
        printed(&result),
        [
            "error [spec] specs/changes/refunds/design.md:9: SPEC306 the change needs more than 64 reads of the history; rebase the deltas onto fewer commits"
        ]
    );
    assert_eq!(git.asked, []);
}

/// SPEC305 (architecture note 1): a MODIFIED block whose fence closes only in the block that follows
/// it, in the living file, is refused, though that closing fence makes the file read as fenced text.
#[test]
fn spec305_a_modified_block_whose_fence_closes_only_after_the_block_is_refused() {
    let fenced = req(2, "answer").replacen("Scenario:", "```text\ncode\n```\n\nScenario:", 1);
    let spec = living(&[req(1, "answer"), fenced], "\n## Notes\n\nProse.\n");
    let open = format!("{}```text\nnever closed\n", modified(1, COMMIT, "twice"));
    let store = store(
        &spec,
        &deltas_md(&[], &[open], &[]),
        &design_only_prose(&["REQ-ORD-001"]),
    );
    let result = plan(&store, &mut Git::default().with(COMMIT, SPEC, &spec));
    let found = refusal(&result);
    assert!(
        found.contains(&"specs/orders/spec.md SPEC305".to_owned()),
        "{found:?}"
    );
}
