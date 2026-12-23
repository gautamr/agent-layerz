---
id: TASK-180.3
title: >-
  alz check docs: the repo-role rules, path:line findings with rule IDs, and the
  allow-list
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-21T14:14:00Z'
updated_date: '2026-12-23T21:00:00Z'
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
- [x] #1 In repo role, alz check docs reports, each under its spec rule ID: a backlog/ folder; history narration (lines naming a task by a declared ID pattern, "moved by" lines, changelog or history sections); evidence or audit folders; raw sources (chat exports, PDFs, images) outside the ignored sources folder; docs with missing or invalid front matter. Each rule has a test that fails on a bad fixture and passes on a clean one (test names)
- [x] #2 A pointer to a decision or story by one ID (for example "See decision-12") does not count as narration, with a test (test name)
- [x] #3 Each finding prints as path:line, rule ID and message, sorted by path then line and byte-identical across runs; the command exits with the spec's non-zero code on any finding and 0 on none (test names)
- [x] #4 An allow-listed file is not reported for the rules its entry covers, and an entry that matches no file is handled as the spec says, with tests (test names)
- [x] #5 The check reads only inside the repository root through alz-io, follows no link out of it, writes nothing and applies the spec's read limits; a security review finds no open issue (review notes)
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

Review round 1 of TASK-180.3 (security and code review, no blocker). Applied, in order of the request:
1. Memory: a finding holds its path once (an Arc shared by every finding of the entry) and the map key shares it and the message text; findings of one kind in one doc share one message. No per-file cap was added (needs a spec change and the owner). Test: a_large_doc_deep_in_the_tree_with_many_narration_lines_holds_its_path_once_and_stays_fast (70000 findings, one path allocation; alz-core cannot read the clock, so it asserts the sharing and relies on the harness for time). NOT done: printing still builds one Diagnostic per finding, which copies the path again at print time; a streaming printer is a later change.
2. The first segment of a doc folder is reported too: a root-level doc folder that cannot be opened is DOC904, one that became a link is DOC901; duplicates (a link listed with the root and reached again) are one finding in Check. Tests: a_doc_folder_in_the_root_that_cannot_be_opened_is_reported_and_so_is_one_below_it (alz-io), doc904_a_doc_folder_that_cannot_be_opened_is_reported_and_no_allow_entry_covers_it (binary).
3. The fence scan starts after the front matter: a_fence_opened_inside_front_matter_hides_nothing_of_the_body.
4. DOC108 problems on one line all print, the message is part of the finding key: every_problem_of_the_front_matter_on_line_one_prints_in_the_order_created_last_reviewed_owner, doc108_every_missing_key_prints_in_the_order_created_last_reviewed_owner, two_entries_that_print_the_same_path_keep_each_message_whatever_the_order_of_the_walk.
5. 'cannot be read' is DOC904 (new RuleId::Unreadable); no allow entry covers it (an entry listing it warns): doc904_cannot_be_kept_back_by_an_allow_entry_that_lists_it_and_that_entry_warns, an_entry_the_system_would_not_let_alz_read_is_doc904, the_catalogue_ids_are_the_fourteen_of_the_spec.
6. No unused-allow warning for an entry none of whose rules runs in the role (DOC201 and DOC202 for repo, everything for hub until TASK-180.4): an_allow_entry_whose_rules_did_not_run_in_this_role_is_no_warning.
7. A failure to list the root is the error docs (crates/alz/src/command/check/docs.rs listing_failure). No test: the root cannot be made unlistable while layer.yaml is still read.
8. A docs path whose first segment folds to .git is refused (DocsRefusal::PathGit, all docs paths): a_docs_path_that_starts_inside_git_is_refused_whatever_its_case.
9. A root dot file that is no doc is never opened (Wanted::Nothing): a_root_dot_file_that_is_no_doc_is_never_opened (alz-io), a_root_dot_file_that_is_no_doc_is_never_opened_and_a_doc_or_a_nested_dot_file_is (core).
10. Handles are bounded: the walk is an iterator that holds the folder it is listing, and remembers pending folders by their names and reopens them from the root segment by segment with O_NOFOLLOW (at most two folders open, however deep): a_tree_of_300_levels_with_a_sibling_folder_at_each_is_read_to_the_bottom. It did not turn out large.
Nits: README row for alz check docs and a Documentation rules section; spec wording (the command row no longer says the built check runs git; the check inside alz check and --lock-only is marked planned for TASK-180.5; the 9.5 opener cites TASK-180.4); doc101 test renamed to doc101_a_backlog_folder_in_the_root_fails_with_one_finding_for_the_folder_and_not_its_files plus doc101_a_backlog_config_file_in_the_root_fails; DOC104 does not count '## History#' (a_closing_sequence_of_hashes_counts_only_after_a_space); without_markers is a successors pipeline (a_very_long_run_of_list_numbers_is_read_in_linear_time_without_recursion) and the fold of the walk is Iterator::fold with no state Option.
Spec edits (reason): DOC904 row and wording, findings order by message, the silent-cases paragraph (first segment, handles, dot files, unused-allow rule, root listing failure), the .git docs path rule in 5.2, the fence and closing-hash wording in Lines, planned marks for alz check and --lock-only.
Results (worktree): mise run lint passed; mise run test passed (96 test binaries, 2967 passed, 0 failed); mise run alz:check passed (67 generated files match the layers and the lock); the spec_coverage guard passes. AC #5 stays unchecked: it needs the security review of this round.

Review round 2 of TASK-180.3: findings are printed as they are formatted. Finding now implements Display, which writes the line of its diagnostic (error [docs] <path>[:<line>]: <rule> <message>) straight from the shared path and message; crates/alz/src/command/check/docs.rs print_findings writes each finding to a 64 KiB BufWriter on stderr and then the warnings (Outcome::warnings), so no Diagnostic or String is held for the whole list. Bytes and order are unchanged: the existing sorted and byte-identical tests pass unchanged, and a_finding_displays_the_line_of_its_diagnostic_so_the_command_can_print_it_without_a_copy (core) proves Display equals the diagnostic line and findings plus warnings equal Outcome::diagnostics. New binary test: a_doc_with_very_many_findings_deep_in_the_tree_prints_them_all_in_order (30000 findings under a 60-level path). Outcome::diagnostics stays for tests. Results: mise run lint passed; mise run test passed (96 test binaries, 2969 passed, 0 failed). The result of alz:check from round 1 stands (no .layer or renderer change). AC #5 stays unchecked.

Review round 3 of TASK-180.3 (the walk's memory and syscalls). crates/alz-io/src/fs/repo_root/docs.rs: (a) a queued folder is a Node with its own name and an Rc to its parent node, so siblings share their parents and memory grows with the number of folders; a long chain is freed without recursion (iterative Drop). (b) The visited set is gone: only the paths of the folders of docs.folders are kept (64 at most), so a folder the manifest lists is listed once as its own start and is not queued again by the folder above it; a tree reached without links has one parent a folder. (c) The walk keeps the folder above the one it lists and the one it listed before open, so a sibling or a child opens with one openat relative to a kept handle (O_NOFOLLOW and O_DIRECTORY, through step_into); otherwise the folder above is reopened from the root segment by segment. At most three folders are open; the spec bound (around line 4257) now says three and says what is remembered. Nit 1: open_child refuses an empty segment, '.', '..', or one with '/' or NUL (Stop::Nothing). Nit 2: a folder the walk itself listed that then opens as a file or something else is DOC904 and a link is DOC901 (Stop carries the node; a manifest folder that is missing or no folder stays no finding). Tests: thousands_of_sibling_folders_at_depth_250_are_all_listed and a_folder_listed_by_the_manifest_and_found_below_another_is_listed_once (crates/alz-io/tests/docs_scan.rs); crates/alz-io/src/fs/repo_root/docs/tests.rs: a_folder_the_walk_listed_that_is_now_a_file_or_a_link_is_a_stop_and_one_it_did_not_list_is_not (deterministic: it calls open_child on a node marked listed), a_name_that_is_no_plain_segment_is_never_opened, siblings_share_their_parent_and_a_chain_is_freed_without_recursion (200000-deep chain). The earlier a_tree_of_300_levels_with_a_sibling_folder_at_each_is_read_to_the_bottom still passes. Not measured: the syscall count of the 2000-deep chain with 100000 children (one reopen from the root, then one openat each by design); a tree that has a sibling folder at every level still reopens the parent from the root when the walk returns to it, so that case costs folders times depth in openat calls and nothing in memory. Results: mise run lint passed; mise run test passed (96 test binaries, 2974 passed, 0 failed). AC #5 stays unchecked.

Security review, three rounds (security-reviewer, read-only, 2026-12-23): round 1 no blocker, one should-fix (a path copy per finding) and five nits; round 2 confirmed all six fixed and found one should-fix the new walk brought in (memory and opens growing as folders times depth) and two nits; round 3 on 6391d7e: no blocker, no should-fix, all fixed; AC #5 can be ticked. Code review (reviewer): no blocker, six should-fix and nits, all applied (DOC904 for what cannot be read, every DOC108 problem printed, fences after front matter, no unused-allow warning for rules that do not run, first-segment reporting, README row and section). Residual accepted for a follow-up task: going back up a tree reopens the folder above from the root, so a crafted clone can cost folders times depth openat calls (about 2x10^8, minutes, on Linux at the path limit), time only, no memory, no read outside the root. Spec wording of the walk (the held folders are not checked again if moved during the check) corrected after round 3. Local results on the final commit (my run): mise run lint exit 0; mise run test exit 0, 96 suites, 2974 passed, 0 failed; mise run alz:check: check passed, 67 generated files match.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-21T14:44:00Z

---

decision-55 (proposed) and spec §9.5 define the repo-role rules DOC101 to DOC108 and DOC901 to DOC903, the finding line and the allow-list; §10.3 "alz check docs" the output and exit codes. The code docs joins the §10.1 table with this task and its test (diagnostic_codes guard).

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
alz check docs (repo role): pure rules DOC101 to DOC108 and DOC901 to DOC904 in alz-core (docs_check), a read-only scan in alz-io through the repository root (O_NOFOLLOW and O_DIRECTORY on every open, at most three folders open, 1 MiB and UTF-8 limits, root dot files never opened), and the command, which streams path:line, rule ID and message sorted by path, line, rule and message, and exits 0, 1 or 2. Allow-list per the spec; DOC904 cannot be allowed. Spec 5.2, 9.5, 10.1 and 10.3, README, spec-coverage and CHANGELOG updated. Code review and three security review rounds: no open issue; the reopen-cost residual is TASK-184.
<!-- SECTION:FINAL_SUMMARY:END -->
