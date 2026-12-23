---
id: TASK-180.3
title: >-
  alz check docs: the repo-role rules, path:line findings with rule IDs, and the
  allow-list
status: In Progress
assignee:
  - '@implementer'
created_date: '2026-12-21T14:14:00Z'
updated_date: '2026-12-23T20:15:00Z'
labels:
  - area:rust
  - area:cli
  - area:security
milestone: m-6
dependencies:
  - TASK-180.2
parent_task_id: TASK-180
priority: high
type: feature
ordinal: 333390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In repo role a repository keeps only final-state docs; history, evidence and raw sources belong on the hub. This is the standalone command; running it inside alz check is a later subtask. The check reads untrusted files, so it needs a security review.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In repo role, alz check docs reports, each under its spec rule ID: a backlog/ folder; history narration (lines naming a task by a declared ID pattern, "moved by" lines, changelog or history sections); evidence or audit folders; raw sources (chat exports, PDFs, images) outside the ignored sources folder; docs with missing or invalid front matter. Each rule has a test that fails on a bad fixture and passes on a clean one (test names)
- [ ] #2 A pointer to a decision or story by one ID (for example "See decision-12") does not count as narration, with a test (test name)
- [ ] #3 Each finding prints as path:line, rule ID and message, sorted by path then line and byte-identical across runs; the command exits with the spec's non-zero code on any finding and 0 on none (test names)
- [ ] #4 An allow-listed file is not reported for the rules its entry covers, and an entry that matches no file is handled as the spec says, with tests (test names)
- [ ] #5 The check reads only inside the repository root through alz-io, follows no link out of it, writes nothing and applies the spec's read limits; a security review finds no open issue (review notes)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Core (alz-core, pure): new module docs_check: Scope (what is left out and what to read), Entry/What/Contents (the in-memory listing), rule modules (names: DOC101/105/106; lines: DOC102-104; front_matter: DOC107/108; links and limits: DOC901-903), Finding (path, line, rule, message; sorted and deduped), the allow-list and its unmatched-entry warnings, Check as a fold over entries (bounded memory). Diagnostic code docs and a path:line place.
2. alz-io: RepoRoot::scan_docs(scope, init, step): folder by folder from the root handle, O_NOFOLLOW on every part, a link becomes What::Link and is never followed, docs read up to 1 MiB, other files first 16 bytes, nothing written.
3. Binary: alz check docs subcommand (no option), reads layer.yaml and layer.lock as every command, prints findings sorted on stderr, warnings, then the summary line; exit 0/1/2.
4. Spec: 9.5 (built for repo role, choices the spec left open), 10.1 docs row and command row, 10.3, 5.2 wording; spec-coverage rows; CHANGELOG line.
5. Tests first, from the spec: unit tests for each rule on bad and clean input, the pointer-not-narration case, ordering and determinism, allow-list, links and limits in alz-io, assert_cmd tests with fixtures under fixtures/ for exit codes and output, diagnostic_codes case for docs.
6. Verify: mise run lint, mise run test, mise run alz:check; record exact results in the notes.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Security checklist from the review of feat/docs-section, for the reading code of this task: read folder by folder through the repository-root capability; open each part with O_NOFOLLOW and report a link as DOC901 rather than follow it; put "--" before every path in git commands; run git with --literal-pathspecs so "*", "?" and "[" in names are not patterns.

Built and verified in the worktree on feat/doc-repo-rules (not pushed). AC #5 is NOT checked: it needs the security review.

Commits: 6945239 (alz-core pure rules), 277d037 (alz-io scan), cf10961 (alz check docs command, fixtures/docs-check), 27bb60a (spec, spec-coverage, CHANGELOG, diagnostic_codes case).

Where: crates/alz-core/src/docs_check/ (pure: Scope, Entry, Check as a fold, rules, allow-list), crates/alz-io/src/fs/repo_root/docs.rs (RepoRoot::scan_docs: folder by folder, O_NOFOLLOW per part, a link is an entry and never followed, docs up to 1 MiB, other files first 16 bytes, nothing written), crates/alz/src/command/check/docs.rs (wiring and exit code).

Tests per AC (crates/alz/tests/check_docs.rs unless a path is given):
- AC1 (each rule, bad and clean): doc101_a_backlog_folder_in_the_root_fails_and_a_repository_without_one_passes, doc102_a_line_that_names_a_task_by_its_id_fails_with_path_and_line, doc103_a_line_that_narrates_a_move_fails_with_path_and_line, doc104_a_changelog_or_history_heading_fails_with_path_and_line, doc105_an_evidence_folder_in_a_doc_folder_fails_and_names_the_folder, doc106_raw_sources_by_name_or_first_bytes_fail_and_a_diagram_in_svg_passes, doc107_a_doc_in_a_doc_folder_without_front_matter_fails_and_a_root_doc_needs_none, doc108_invalid_front_matter_fails_at_the_line_of_the_key_and_prints_no_value, doc901_a_link_out_of_the_repository_is_reported_and_never_followed, doc901_a_doc_folder_that_is_a_link_is_reported_and_not_entered, doc902_and_doc903_a_doc_over_1_mib_or_not_utf8_is_reported_and_not_read, a_clean_repository_passes_and_counts_the_docs_it_read. Core: the doc101_* to doc108_*, doc901_*, doc902_and_doc903_* tests of crates/alz-core/src/docs_check/tests.rs, plus lines/tests.rs, front_matter/tests.rs and raw_source.rs.
- AC2: a_pointer_to_one_decision_by_its_id_is_not_narration (check_docs.rs and crates/alz-core/src/docs_check/lines/tests.rs), a_decision_template_in_history_ids_makes_that_id_a_history_id.
- AC3: findings_come_sorted_by_path_then_line_and_the_same_bytes_every_run, the_exit_code_is_1_for_any_finding_and_0_for_none, a_manifest_without_a_docs_section_is_an_error_and_exit_1, an_option_or_an_argument_after_check_docs_is_a_usage_error (exit 2), an_invalid_docs_section_stops_the_command_with_the_manifest_error; core: findings_are_sorted_by_path_then_line_none_first_then_rule_and_each_appears_once, the_same_entries_in_any_order_print_the_same_bytes.
- AC4: an_allowed_finding_is_not_reported_and_an_entry_that_matches_nothing_is_a_warning, an_allow_entry_covers_only_the_rules_it_lists, the_reason_of_an_allow_entry_is_never_printed; core: an_allow_entry_* and an_entry_that_keeps_no_finding_back_is_a_warning_naming_its_index_and_the_exit_is_unchanged.
- AC5 evidence for the reviewer (crates/alz-io/tests/docs_scan.rs): a_link_is_an_entry_of_its_own_and_is_never_followed_out_of_the_repository, a_doc_folder_that_is_a_link_or_lies_under_one_is_reported_and_not_entered, a_dangling_link_is_a_link_too, a_doc_of_exactly_1_mib_is_read_and_one_byte_more_is_too_large, a_doc_that_is_not_utf8_is_reported_as_such_and_a_byte_order_mark_is_kept_as_text, only_the_first_16_bytes_of_a_file_that_is_not_a_doc_are_read, a_fifo_is_no_regular_file_and_does_not_block_the_scan, a_scan_writes_nothing_and_a_hub_reads_nothing; check_docs.rs: the_check_writes_nothing_whatever_it_finds. alz-core has no I/O. No git is run by this task (the sources rules, TASK-180.4, will need git with -- and --literal-pathspecs).

Verification (run in the worktree): mise run lint passed (fmt and clippy -D warnings). mise run test passed: 96 test binaries, 2951 passed, 0 failed. mise run alz:check passed: "check passed: 67 generated files match the layers and the lock". cargo test -p alz-test-support --test spec_coverage passed (9 tests); diagnostic_codes guard passes with the new docs case.

Choices where the spec was silent, each written into spec 9.5 "What the check does when the rules are silent" (and 10.1 docs row, 10.3, 5.2 wording): a file or folder that cannot be opened or listed is "error [docs] <path>: cannot be read" with no rule id (not allowable, counts as a finding, the walk goes on); a listed doc folder that is or lies under a link is DOC901 at the first link; exclusions compare the path itself and the walk does not list below an excluded folder, DOC101 is never left out by docs.ignore; non-Unicode names are shown with U+FFFD; the file count of "docs check passed" counts docs read as text; warnings for unmatched allow entries print after the findings; a hub reads nothing and passes with 0 files read until TASK-180.4; RIFF/ftyp/ZIP kind rules.

Open: AC #5 security review; TASK-180.4 (DOC201, DOC202) and TASK-180.5 (inside alz check) are not done; Windows is untouched (decision for the owner). Binary tests make links with ScratchDir::make_link because the alz crate's clippy.toml bans std::os::unix::fs::symlink; alz-io tests use std symlink directly.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-21T14:44:00Z

---

decision-55 (proposed) and spec §9.5 define the repo-role rules DOC101 to DOC108 and DOC901 to DOC903, the finding line and the allow-list; §10.3 "alz check docs" the output and exit codes. The code docs joins the §10.1 table with this task and its test (diagnostic_codes guard).

---
<!-- COMMENTS:END -->
