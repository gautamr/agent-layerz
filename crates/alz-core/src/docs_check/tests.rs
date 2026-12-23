//! Spec §9.5 and §10.3 "alz check docs": every rule of the repo role on a bad and a clean input,
//! the finding line, the order and the allow-list. The rules are pure functions over entries, so
//! these tests build the listing in memory; the walk is tested in `alz-io` and the command in
//! `alz`.

use crate::docs_check::{Check, Contents, DocText, Entry, Origin, Outcome, Scope, Wanted, What};
use crate::path::SafeRelPath;
use crate::stack::Manifest;
use crate::stack::docs::DocsSection;
use crate::yaml::{YamlText, parse};

const GOOD_FRONT: &str =
    "---\ncreated: 2026-01-15\nlast-reviewed: 2026-02-01\nowner: architect\n---\n";

fn section(extra: &str) -> DocsSection {
    let document = format!("stack:\n  - source: path:./.layer\ndocs:\n  role: repo\n{extra}");
    let text = YamlText::from_bytes(document.as_bytes()).expect("text");
    Manifest::from_yaml(&parse(&text).expect("YAML"))
        .expect("a valid manifest")
        .docs()
        .cloned()
        .expect("a docs section")
}

fn run_with(section: &DocsSection, locked: &[&str], entries: &[Entry]) -> Outcome {
    let locked: Vec<SafeRelPath> = locked
        .iter()
        .map(|path| SafeRelPath::try_from(*path).expect("a safe path"))
        .collect();
    let scope = Scope::of(section, &locked);
    entries
        .iter()
        .fold(Check::new(section, &scope), Check::see)
        .finish()
}

fn run(entries: &[Entry]) -> Outcome {
    run_with(&section(""), &[], entries)
}

/// The findings as the lines the command prints.
fn printed(outcome: &Outcome) -> Vec<String> {
    outcome
        .diagnostics()
        .iter()
        .map(ToString::to_string)
        .collect()
}

fn doc(path: &str, origin: Origin, text: &str) -> Entry {
    Entry::new(
        path,
        origin,
        What::File(Contents::Doc(DocText::Text(text.to_owned()))),
    )
}

fn in_folder(path: &str, text: &str) -> Entry {
    doc(path, Origin::DocFolder, text)
}

fn good(body: &str) -> String {
    format!("{GOOD_FRONT}{body}")
}

fn folder(path: &str, origin: Origin) -> Entry {
    Entry::new(path, origin, What::Folder)
}

fn head(path: &str, origin: Origin, bytes: &[u8]) -> Entry {
    Entry::new(path, origin, What::File(Contents::Head(bytes.to_vec())))
}

fn link(path: &str, origin: Origin) -> Entry {
    Entry::new(path, origin, What::Link)
}

// ---- AC1: one test per rule, a bad input and a clean one ----

#[test]
fn doc101_reports_a_backlog_folder_or_config_in_the_root_and_passes_a_root_without_one() {
    let bad = run(&[
        folder("backlog", Origin::Root),
        folder(".Backlog", Origin::Root),
        head("backlog.config.yml", Origin::Root, b"x"),
    ]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] .Backlog/: DOC101 a task board belongs on the hub",
            "error [docs] backlog.config.yml: DOC101 a task board belongs on the hub",
            "error [docs] backlog/: DOC101 a task board belongs on the hub",
        ]
    );
    let clean = run(&[
        folder("docs", Origin::Root),
        folder("docs/backlog", Origin::DocFolder),
        head("README.txt", Origin::Root, b"x"),
    ]);
    assert_eq!(printed(&clean), Vec::<String>::new());
}

#[test]
fn doc101_is_not_left_out_by_docs_ignore() {
    let ignored = section("  ignore: [\"backlog\", \"backlog/**\"]\n");
    let outcome = run_with(&ignored, &[], &[folder("backlog", Origin::Root)]);
    assert_eq!(printed(&outcome).len(), 1);
}

#[test]
fn doc102_reports_a_line_that_names_a_task_with_the_template_and_never_the_line() {
    let bad = run(&[in_folder(
        "docs/payments.md",
        &good("Intro\nBuilt in TASK-180 for the secret launch.\n"),
    )]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] docs/payments.md:7: DOC102 names a task by the history id task-<n>; point to one decision or story with the front matter ref"
        ]
    );
    assert!(!printed(&bad).join("").contains("secret"));
    let clean = run(&[in_folder(
        "docs/payments.md",
        &good("Intro\nSee decision-12.\n"),
    )]);
    assert_eq!(printed(&clean), Vec::<String>::new());
}

#[test]
fn doc102_uses_the_history_ids_of_the_manifest() {
    let with_template = section("  history_ids: [\"T-<n>\"]\n");
    let outcome = run_with(
        &with_template,
        &[],
        &[doc("NOTES.md", Origin::Root, "Fixed by T-42.\n")],
    );
    assert_eq!(
        printed(&outcome),
        vec![
            "error [docs] NOTES.md:1: DOC102 names a task by the history id T-<n>; point to one decision or story with the front matter ref"
        ]
    );
}

#[test]
fn doc103_reports_a_line_that_narrates_a_move_or_a_review_and_passes_a_clean_doc() {
    let bad = run(&[doc(
        "README.md",
        Origin::Root,
        "# Title\n\n- Moved by the platform team.\n",
    )]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] README.md:3: DOC103 narrates a move or a review; that history belongs on the hub"
        ]
    );
    assert_eq!(
        printed(&run(&[doc(
            "README.md",
            Origin::Root,
            "# Title\n\nThe page moved by hand.\n"
        )])),
        Vec::<String>::new()
    );
}

#[test]
fn doc104_reports_a_history_heading_and_passes_a_doc_without_one() {
    let bad = run(&[doc(
        "README.md",
        Origin::Root,
        "# Title\n\n## Change history\n",
    )]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] README.md:3: DOC104 a changelog or history section; that history belongs on the hub"
        ]
    );
    assert_eq!(
        printed(&run(&[doc(
            "README.md",
            Origin::Root,
            "# Title\n\n## Usage\n"
        )])),
        Vec::<String>::new()
    );
}

#[test]
fn changelog_md_in_the_root_is_exempt_from_doc104_but_not_from_doc102_and_doc103() {
    let outcome = run(&[
        doc(
            "Changelog.MD",
            Origin::Root,
            "# Changelog\n\n- Done in task-9\nmoved by hand\n",
        ),
        doc(
            "docs/CHANGELOG.md",
            Origin::DocFolder,
            &good("# Changelog\n"),
        ),
    ]);
    assert_eq!(
        printed(&outcome),
        vec![
            "error [docs] Changelog.MD:3: DOC102 names a task by the history id task-<n>; point to one decision or story with the front matter ref",
            "error [docs] Changelog.MD:4: DOC103 narrates a move or a review; that history belongs on the hub",
            "error [docs] docs/CHANGELOG.md:6: DOC104 a changelog or history section; that history belongs on the hub",
        ]
    );
}

#[test]
fn doc105_reports_an_evidence_or_audit_folder_in_the_root_or_a_doc_folder() {
    let bad = run(&[
        folder("Audit", Origin::Root),
        folder("docs/evidence", Origin::DocFolder),
        folder("docs/a/b/review-evidence", Origin::DocFolder),
    ]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] Audit/: DOC105 an evidence or audit folder; evidence belongs on the hub",
            "error [docs] docs/a/b/review-evidence/: DOC105 an evidence or audit folder; evidence belongs on the hub",
            "error [docs] docs/evidence/: DOC105 an evidence or audit folder; evidence belongs on the hub",
        ]
    );
    let clean = run(&[
        folder("docs/guides", Origin::DocFolder),
        folder("histories", Origin::Root),
    ]);
    assert_eq!(printed(&clean), Vec::<String>::new());
}

#[test]
fn doc106_reports_a_raw_source_by_name_or_by_first_bytes_and_names_its_kind() {
    let bad = run(&[
        Entry::new(
            "docs/kickoff.pdf",
            Origin::DocFolder,
            What::File(Contents::NotRead),
        ),
        head("export", Origin::Root, b"PK\x03\x04rest"),
        head(
            "docs/shot",
            Origin::DocFolder,
            &[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A],
        ),
        Entry::new(
            "docs/call.VTT",
            Origin::DocFolder,
            What::File(Contents::NotRead),
        ),
    ]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] docs/call.VTT: DOC106 a raw source (transcript or mail); keep it in the ignored sources folder or on the hub",
            "error [docs] docs/kickoff.pdf: DOC106 a raw source (PDF); keep it in the ignored sources folder or on the hub",
            "error [docs] docs/shot: DOC106 a raw source (image); keep it in the ignored sources folder or on the hub",
            "error [docs] export: DOC106 a raw source (archive); keep it in the ignored sources folder or on the hub",
        ]
    );
    let clean = run(&[
        head("docs/diagram.svg", Origin::DocFolder, b"<svg"),
        head("docs/data.csv", Origin::DocFolder, b"a,b"),
        head("LICENSE", Origin::Root, b"MIT"),
    ]);
    assert_eq!(printed(&clean), Vec::<String>::new());
}

#[test]
fn doc107_reports_a_doc_in_a_doc_folder_without_front_matter_and_not_a_root_doc() {
    let bad = run(&[in_folder("docs/payments.md", "# Payments\n")]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] docs/payments.md:1: DOC107 no front matter; add created, last-reviewed and owner"
        ]
    );
    let clean = run(&[
        in_folder("docs/payments.md", &good("# Payments\n")),
        doc("README.md", Origin::Root, "# Readme\n"),
    ]);
    assert_eq!(printed(&clean), Vec::<String>::new());
}

#[test]
fn doc108_reports_invalid_front_matter_with_the_key_and_never_the_value() {
    let bad = run(&[in_folder(
        "docs/payments.md",
        "---\ncreated: 2026-01-15\nlast-reviewed: 15 Jan\nowner: Jane Doe\n---\n# P\n",
    )]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] docs/payments.md:3: DOC108 last-reviewed is not a date written YYYY-MM-DD",
            "error [docs] docs/payments.md:4: DOC108 owner is not a role or a board handle",
        ]
    );
}

#[test]
fn doc108_checks_the_keys_of_docs_front_matter() {
    let with_status = section("  front_matter: [status]\n");
    let bad = run_with(&with_status, &[], &[in_folder("docs/a.md", &good("x\n"))]);
    assert_eq!(
        printed(&bad),
        vec!["error [docs] docs/a.md:1: DOC108 status is missing"]
    );
}

#[test]
fn doc901_reports_a_link_in_scope_without_following_it_and_passes_a_tree_without_one() {
    let bad = run(&[
        link("docs/history.md", Origin::DocFolder),
        link("AGENTS.md", Origin::Root),
    ]);
    assert_eq!(
        printed(&bad),
        vec![
            "error [docs] AGENTS.md: DOC901 a link; the docs check does not follow links",
            "error [docs] docs/history.md: DOC901 a link; the docs check does not follow links",
        ]
    );
    assert_eq!(
        printed(&run(&[in_folder("docs/a.md", &good("x\n"))])),
        Vec::<String>::new()
    );
}

#[test]
fn doc902_and_doc903_report_a_doc_that_is_too_large_or_not_utf8_and_it_is_not_read() {
    let outcome = run(&[
        Entry::new(
            "docs/export.md",
            Origin::DocFolder,
            What::File(Contents::Doc(DocText::TooLarge)),
        ),
        Entry::new(
            "docs/notes.md",
            Origin::DocFolder,
            What::File(Contents::Doc(DocText::NotUtf8)),
        ),
    ]);
    assert_eq!(
        printed(&outcome),
        vec![
            "error [docs] docs/export.md: DOC902 larger than 1 MiB; not read",
            "error [docs] docs/notes.md: DOC903 not valid UTF-8; not read",
        ]
    );
    assert_eq!(outcome.files_read(), 0);
}

#[test]
fn an_entry_the_system_would_not_let_alz_read_is_doc904() {
    let outcome = run(&[Entry::new(
        "docs/locked",
        Origin::DocFolder,
        What::Unreadable,
    )]);
    assert_eq!(
        printed(&outcome),
        vec!["error [docs] docs/locked: DOC904 cannot be read"]
    );
}

// ---- what is left out ----

#[test]
fn git_a_path_the_lock_lists_and_a_path_that_matches_docs_ignore_are_left_out_of_the_content_rules()
{
    let ignoring = section("  ignore: [\"docs/api/generated/**\", \"docs/legacy.md\"]\n");
    let outcome = run_with(
        &ignoring,
        &["CLAUDE.md", ".claude/agents/a.md"],
        &[
            link(".git", Origin::Root),
            doc("CLAUDE.md", Origin::Root, "Done in task-1\n"),
            in_folder("docs/api/generated/x.md", "task-1\n"),
            folder("docs/api/generated/evidence", Origin::DocFolder),
            in_folder("docs/legacy.md", "task-1\n"),
            link("docs/api/generated/l.md", Origin::DocFolder),
            Entry::new(
                "docs/api/generated/s.pdf",
                Origin::DocFolder,
                What::File(Contents::NotRead),
            ),
        ],
    );
    assert_eq!(printed(&outcome), Vec::<String>::new());
    let checked = run_with(
        &ignoring,
        &[],
        &[in_folder("docs/api/other.md", "task-1\n")],
    );
    assert!(
        printed(&checked)
            .iter()
            .any(|line| line.contains("docs/api/other.md:1: DOC102")),
        "{:?}",
        printed(&checked)
    );
}

#[test]
fn a_run_that_reads_nothing_is_clean_and_counts_the_docs_it_read() {
    let outcome = run(&[
        in_folder("docs/a.md", &good("x\n")),
        doc("README.md", Origin::Root, "x\n"),
        head("LICENSE", Origin::Root, b"MIT"),
    ]);
    assert_eq!(outcome.files_read(), 2);
    assert_eq!(outcome.findings().len(), 0);
}

// ---- AC3: order and determinism ----

#[test]
fn findings_are_sorted_by_path_then_line_none_first_then_rule_and_each_appears_once() {
    let entries = [
        doc("b.md", Origin::Root, "task-1\nmoved by x\n"),
        doc("a.md", Origin::Root, "# History\ntask-1 and task-2\n"),
        link("a.md.link", Origin::Root),
        folder("evidence", Origin::Root),
        folder("evidence", Origin::Root),
    ];
    let lines = printed(&run(&entries));
    assert_eq!(
        lines,
        vec![
            "error [docs] a.md:1: DOC104 a changelog or history section; that history belongs on the hub",
            "error [docs] a.md:2: DOC102 names a task by the history id task-<n>; point to one decision or story with the front matter ref",
            "error [docs] a.md.link: DOC901 a link; the docs check does not follow links",
            "error [docs] b.md:1: DOC102 names a task by the history id task-<n>; point to one decision or story with the front matter ref",
            "error [docs] b.md:2: DOC103 narrates a move or a review; that history belongs on the hub",
            "error [docs] evidence/: DOC105 an evidence or audit folder; evidence belongs on the hub",
        ]
    );
}

#[test]
fn the_same_entries_in_any_order_print_the_same_bytes() {
    let entries = [
        doc("b.md", Origin::Root, "task-1\nmoved by x\n"),
        doc("a.md", Origin::Root, "# History\n"),
        link("c", Origin::Root),
        folder("audit", Origin::Root),
        in_folder("docs/x.md", "no front matter\n"),
    ];
    let forward = printed(&run(&entries));
    let mut reversed = entries.to_vec();
    reversed.reverse();
    assert_eq!(forward, printed(&run(&reversed)));
    assert_eq!(forward, printed(&run(&entries)));
}

#[test]
fn a_finding_prints_no_control_character_of_a_path() {
    let outcome = run(&[link("a\u{1b}[31m\nb", Origin::Root)]);
    let lines = printed(&outcome);
    assert_eq!(lines.len(), 1);
    assert!(
        lines
            .iter()
            .all(|line| !line.contains('\u{1b}') && !line.contains('\n'))
    );
}

// ---- AC4: the allow-list ----

#[test]
fn an_allow_entry_keeps_back_its_rules_for_its_file_and_for_everything_under_its_folder() {
    let allowing = section(
        "  allow:\n    - path: docs/domain\n      rules: [DOC104]\n      reason: the domain has a history\n    - path: README.md\n      rules: [DOC102, DOC103]\n      reason: quotes ids\n",
    );
    let outcome = run_with(
        &allowing,
        &[],
        &[
            in_folder("docs/domain/order.md", &good("## History\ntask-1\n")),
            doc(
                "README.md",
                Origin::Root,
                "task-1\nmoved by x\n## History\n",
            ),
        ],
    );
    // README.md keeps DOC104 and docs/domain/order.md keeps DOC102: the entries list other rules.
    assert_eq!(
        printed(&outcome),
        vec![
            "error [docs] README.md:3: DOC104 a changelog or history section; that history belongs on the hub",
            "error [docs] docs/domain/order.md:7: DOC102 names a task by the history id task-<n>; point to one decision or story with the front matter ref",
        ]
    );
}

#[test]
fn an_allow_entry_covers_a_folder_finding_and_compares_paths_after_case_folding() {
    let allowing = section(
        "  allow:\n    - path: Docs/Evidence\n      rules: [DOC105]\n      reason: kept on purpose\n",
    );
    let outcome = run_with(
        &allowing,
        &[],
        &[folder("docs/evidence", Origin::DocFolder)],
    );
    assert_eq!(printed(&outcome), Vec::<String>::new());
}

#[test]
fn an_allow_entry_does_not_cover_a_sibling_whose_name_only_starts_with_its_path() {
    let allowing =
        section("  allow:\n    - path: docs/a\n      rules: [DOC102]\n      reason: quotes ids\n");
    let outcome = run_with(
        &allowing,
        &[],
        &[in_folder("docs/ab.md", &good("task-1\n"))],
    );
    assert_eq!(outcome.findings().len(), 1);
}

#[test]
fn an_entry_that_keeps_no_finding_back_is_a_warning_naming_its_index_and_the_exit_is_unchanged() {
    let allowing = section(
        "  allow:\n    - path: docs/a.md\n      rules: [DOC102]\n      reason: one\n    - path: docs/gone.md\n      rules: [DOC102]\n      reason: two\n    - path: docs/a.md\n      rules: [DOC104]\n      reason: three\n",
    );
    let outcome = run_with(&allowing, &[], &[in_folder("docs/a.md", &good("task-1\n"))]);
    assert_eq!(outcome.findings().len(), 0);
    assert_eq!(
        printed(&outcome),
        vec![
            "warning [docs] layer.yaml: docs.allow[1] matches no finding; remove it",
            "warning [docs] layer.yaml: docs.allow[2] matches no finding; remove it",
        ]
    );
    assert!(!outcome.diagnostics().has_errors());
}

#[test]
fn the_reason_of_an_allow_entry_is_never_printed() {
    let allowing = section(
        "  allow:\n    - path: docs/gone.md\n      rules: [DOC102]\n      reason: a private reason\n",
    );
    let outcome = run_with(&allowing, &[], &[]);
    assert!(!printed(&outcome).join("\n").contains("private"));
}

#[test]
fn a_link_the_allow_list_covers_is_not_reported() {
    let allowing = section(
        "  allow:\n    - path: AGENTS.md\n      rules: [DOC901]\n      reason: points at CLAUDE.md\n",
    );
    let outcome = run_with(&allowing, &[], &[link("AGENTS.md", Origin::Root)]);
    assert_eq!(outcome.findings().len(), 0);
}

// ---- roles ----

#[test]
fn a_hub_reads_nothing_until_the_sources_rules_are_built() {
    let document = "stack:\n  - source: path:./.layer\ndocs:\n  role: hub\n";
    let text = YamlText::from_bytes(document.as_bytes()).expect("text");
    let hub = Manifest::from_yaml(&parse(&text).expect("YAML"))
        .expect("valid")
        .docs()
        .cloned()
        .expect("docs");
    assert!(!Scope::of(&hub, &[]).reads());
    assert!(Scope::of(&section(""), &[]).reads());
}

// ---- the review round of TASK-180.3 ----

#[test]
fn doc904_cannot_be_kept_back_by_an_allow_entry_that_lists_it_and_that_entry_warns() {
    let allowing = section(
        "  allow:\n    - path: docs\n      rules: [DOC904]\n      reason: a folder that cannot be listed\n",
    );
    let outcome = run_with(
        &allowing,
        &[],
        &[Entry::new(
            "docs/locked",
            Origin::DocFolder,
            What::Unreadable,
        )],
    );
    assert_eq!(
        printed(&outcome),
        vec![
            "error [docs] docs/locked: DOC904 cannot be read",
            "warning [docs] layer.yaml: docs.allow[0] matches no finding; remove it"
        ]
    );
}

#[test]
fn every_problem_of_the_front_matter_on_line_one_prints_in_the_order_created_last_reviewed_owner() {
    let outcome = run(&[in_folder("docs/a.md", "---\nteam: x\n---\n# A\n")]);
    assert_eq!(
        printed(&outcome),
        vec![
            "error [docs] docs/a.md:1: DOC108 created is missing",
            "error [docs] docs/a.md:1: DOC108 last-reviewed is missing",
            "error [docs] docs/a.md:1: DOC108 owner is missing",
        ]
    );
}

#[test]
fn two_entries_that_print_the_same_path_keep_each_message_whatever_the_order_of_the_walk() {
    let ids = section("  history_ids: [\"task-<n>\", \"PROJ-<n>\"]\n");
    let first = in_folder("docs/a.md", &format!("{GOOD_FRONT}task-1\n"));
    let second = in_folder("docs/a.md", &format!("{GOOD_FRONT}PROJ-2\n"));
    let forward = printed(&run_with(&ids, &[], &[first.clone(), second.clone()]));
    let backward = printed(&run_with(&ids, &[], &[second, first]));
    assert_eq!(forward, backward);
    assert_eq!(forward.len(), 2, "{forward:?}");
}

#[test]
fn an_allow_entry_whose_rules_did_not_run_in_this_role_is_no_warning() {
    let sources = "  allow:\n    - path: docs\n      rules: [DOC201, DOC202]\n      reason: the sources rules\n    - path: docs/x\n      rules: [DOC201, DOC104]\n      reason: one that runs\n";
    assert_eq!(
        printed(&run_with(&section(sources), &[], &[])),
        vec!["warning [docs] layer.yaml: docs.allow[1] matches no finding; remove it"]
    );
    let hub = format!("stack:\n  - source: path:./.layer\ndocs:\n  role: hub\n{sources}");
    let text = YamlText::from_bytes(hub.as_bytes()).expect("text");
    let hub = Manifest::from_yaml(&parse(&text).expect("YAML"))
        .expect("valid")
        .docs()
        .cloned()
        .expect("docs");
    assert_eq!(printed(&run_with(&hub, &[], &[])), Vec::<String>::new());
}

#[test]
fn a_root_dot_file_that_is_no_doc_is_never_opened_and_a_doc_or_a_nested_dot_file_is() {
    let scope = Scope::of(&section(""), &[]);
    assert_eq!(scope.wants(".env"), Wanted::Nothing);
    assert_eq!(scope.wants(".env.local"), Wanted::Nothing);
    assert_eq!(scope.wants(".notes.md"), Wanted::Text);
    assert_eq!(scope.wants("docs/.env"), Wanted::Head);
    assert_eq!(scope.wants("README"), Wanted::Head);
}

/// Spec §9.5 "Findings": a doc with very many findings holds its path and each message once, so
/// every finding shares the allocation of the path; the run is bounded by the test harness.
#[test]
fn a_large_doc_deep_in_the_tree_with_many_narration_lines_holds_its_path_once_and_stays_fast() {
    let path = format!("docs/{}big.md", "d/".repeat(400));
    let text = format!("{GOOD_FRONT}{}", "Moved by hand\n".repeat(70_000));
    assert!(text.len() < 1_048_576);
    let outcome = run(&[in_folder(&path, &text)]);
    let findings = outcome.findings();
    assert_eq!(findings.len(), 70_000);
    assert!(
        findings
            .iter()
            .all(|finding| finding.shares_path_with(&findings[0]))
    );
}

#[test]
fn a_finding_displays_the_line_of_its_diagnostic_so_the_command_can_print_it_without_a_copy() {
    let outcome = run_with(
        &section(
            "  allow:\n    - path: gone.md\n      rules: [DOC102]\n      reason: it is gone\n",
        ),
        &[],
        &[
            in_folder(
                "docs/a.md",
                &format!("{GOOD_FRONT}task-1\nMoved by hand\n## History\n"),
            ),
            in_folder("docs/b.md", "no front matter\n"),
            Entry::new("docs/locked", Origin::DocFolder, What::Unreadable),
            Entry::new("docs/evidence", Origin::DocFolder, What::Folder),
            Entry::new("docs/l", Origin::DocFolder, What::Link),
        ],
    );
    assert!(outcome.findings().len() >= 6);
    let lines = |texts: Vec<String>| {
        texts
            .iter()
            .map(|text| text.clone() + "\n")
            .collect::<Vec<_>>()
            .concat()
    };
    let by_display = lines(outcome.findings().iter().map(ToString::to_string).collect());
    let by_diagnostics = lines(
        outcome
            .findings()
            .iter()
            .cloned()
            .map(|finding| finding.into_diagnostic().to_string())
            .collect(),
    );
    assert_eq!(by_display, by_diagnostics);
    assert_eq!(
        format!("{}{}", by_display, outcome.warnings()),
        outcome.diagnostics().to_string()
    );
}
