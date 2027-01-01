---
id: TASK-185.2
title: >-
  alz spec lint: ids, EARS, scenarios, markers, delta integrity, intake mapping
  and links, with rule ids and CI exit codes
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
updated_date: '2026-12-31T09:39:00Z'
labels:
  - area:rust
  - area:cli
dependencies:
  - TASK-185.1
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 342390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A spec gate is only as strict as its check: an agent can declare a spec ready while ids clash, a requirement has no scenario or a clarification marker is left. A deterministic Rust check makes the spec-ready gate mechanical and lets CI enforce it. It reads untrusted repository content, so it needs a security review.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 alz spec lint reads specs, intake files and changes, prints each finding as path:line with its rule id, and exits 0 with no finding, 1 on a finding, 2 on a usage error
- [x] #2 It reports duplicate or reused ids (removed ids included), a requirement not in EARS form, a requirement without a scenario, a NEEDS CLARIFICATION marker, a MODIFIED or REMOVED delta naming an id that does not exist, an intake item without a source reference or mapped to neither a requirement id nor an open question, and a link that does not resolve inside the repository
- [x] #3 It reads only through the repository-root capability, never follows a link, bounds file sizes, and writes nothing; a security review finds no blocker
- [x] #4 Tests written from the spec with generic fixtures cover every rule, and the spec section and CHANGELOG change in the same pull request
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implementation notes (implementer, branch feat/spec-lint-task-185.2; not pushed).

Built: alz spec lint [--change <id> [--gate <gate>]] [--scenarios]. Rules SPEC101, 102, 110 to 117, 120, 121, 130 to 135, 140 to 147, 150, 151, 160 and SPEC901 to 904.
- alz-core spec module: pure parsing and rules over a SpecSource port (list, read, look); a parsed model (Block, Deltas, IdAt) that trace and archive can reuse; 84 unit tests over an in-memory store, one or more per rule.
- alz-io: RepoRoot::spec_reader() implements SpecSource: component walk with O_NOFOLLOW and O_NONBLOCK, fstat on the handle, 1 MiB cap, UTF-8 check, listing with a caller limit; no write path. 8 integration tests (links, fifo, big, non-UTF-8, tree unchanged).
- alz: spec lint command; clap value enum for the 7 gates; --gate requires --change. 11 assert_cmd tests over fixtures/spec-lint/clean. New diagnostic code spec (spec 10.1 table, diagnostic_codes case).
- Docs: spec 9.6 and 10 updated, spec-coverage rows, CHANGELOG line.
Checks run: mise run rust:check exit 0 (2954 tests passed, 0 failed); mise run alz:check exit 0. rust:ci (doc, MSRV, deny, audit) was not run.

Card vs spec: the card says exit 0/1/2; the spec 9.6 Findings and 10.1 also give 70 for an internal failure, handled by main. The spec wins.

Decisions where the spec was silent or ambiguous (all written into spec 9.6 "Findings"):
1. Summary on stdout: "spec lint: N files read, E findings, K open clarification markers" plus one line per file with open markers; it names no scenario without --scenarios.
2. Usage errors (exit 2, nothing on stdout): bad change id, a change that is not open, --gate without --change, an unknown gate.
3. A store the OS cannot read: error [spec] <path>: cannot be read: <cause>, no rule id, exit 1.
4. SPEC904 is deterministic: a folder whose listing does not fit in the remaining 10000 entries is not read, SPEC904 names specs/, nothing after it is read.
5. --change keeps findings under specs/changes/<id>/, specs/README.md, specs/ and the gate rules; open markers are counted likewise.
6. A list position (requirements, Covers) that is not an id is SPEC110; a Requirement cell starting with REQ- that breaks the grammar is SPEC110, other non-mapping text is SPEC143; an empty Covers is SPEC160.
7. SPEC113 is not decided without a usable README table; SPEC111, 112, 131, 144 are not decided while a file they need was unread.
8. Images in links count as links; code spans are not skipped; SPEC151 is raised without --scenarios and without probing the folder.
9. A missing specs/ is SPEC101 at specs/README.md; .gitkeep is ignored only as a regular file; a link in the layout is SPEC901, any other stray entry SPEC102.
10. Archived deltas.md is read only for the ids it uses (SPEC112).
11. Findings of one rule on several lines of a whole file collapse by the (path, line, rule) rule.

Open: AC3 (read-only, no link, bounds, writes nothing) is built and tested but left unchecked for the security review. The unknown-change usage error prints "Usage: alz <COMMAND>" from clap, a cosmetic point. Coverage rows for Hidden scenarios, Gates, Read limits and Rule catalogue stay planned because trace, archive, the contract check and the hooks share them.

Review fixes (two fresh-context reviews), one commit each on feat/spec-lint-task-185.2:
- B1 scenario steps built in one pass; a step run ends at the next Scenario: line (spec 9.6 Scenarios).
- B2 context rows, ids of the changes and ids of each living spec indexed once (BTreeMap/BTreeSet); the checks that ran per block now run once.
- B3 link_targets is one left-to-right pass with forward-only cursors (1 MiB line test).
- B4 clause splitter keeps the next place of each delimiter. S1 marker scan uses forward-only searches, a semicolon index and a content cursor.
- Each of B1 to B4 and S1 has a crafted-input test with a time bound (8 to 20 s, runs take about a second). I did not run those tests against the old code to see them fail.
- H1 --change keeps SPEC102 and SPEC901 to SPEC904 for every file a rule of the change may need (all but the files of another change other than its deltas.md); a run cannot pass having checked nothing; failing-scenario test; spec 9.6 restated.
- M1 after SPEC904 the walk is marked incomplete and SPEC101, SPEC112, SPEC131, SPEC144, SPEC147 do not run; the test records every list and read and shows nothing after the stop is touched and only SPEC904 is reported.
- M2 SpecSource::list and read take a SafeRelPath; the io reader opens its segments; a ".." path cannot be built.
- M3 and L6 recorded in 9.6: list-position SPEC110, empty Covers SPEC160, link into .git is SPEC150, spec without Requirements heading.
- L1 LintOptions holds one Option of Scope(change, Option gate). L3 hidden scenario folders are ContextName (changes, archive, scenarios refused). L4 is_hidden compares ASCII case-insensitively (SPEC151 for ../Scenarios/..). L5 numeric ordering test; read-once test counts reads. L6 removed Rule::ALL, ReqId::number, ArchiveName::change, Block::based_on, Problem::line and rule and the unused as_str methods (TASK-185.3 adds back what it needs).
- L2 not done as asked: a failed stdout write exits 1, not 70, because decision-26, report.rs, closed_stdout.rs and 10.1 treat an unwritable output as an ordinary failure. It now prints "alz: cannot write its output" on stderr as the other commands do.
- Skipped as agreed: splitting tests.rs, survey.rs, intake.rs; functional rewrites of delta_file.rs and markdown.rs.
Checks: mise run rust:check exit 0 (2967 tests passed, 0 failed); mise run alz:check exit 0. rust:ci not run.

Security re-review fixes, one commit each:
- NB1 link targets of a line are disjoint (a ]( inside the previous target, or before the > ending an angle target, starts no link) and a target over 4096 bytes is SPEC150 without a lookup; spec 9.6 Links records both; tests for the ) and > forms with 20000 repeats and a time bound, and one that a later link is still a link.
- S3 a link segment over 255 bytes is SPEC150 without a lookup in the walk, and the reader's look answers absent instead of failing with ENAMETOOLONG; tests in alz-core (no lookup recorded, run goes on) and alz-io.
- N3 is_hidden compares the first segment after the Unicode folds U+017F, U+212A, U+0131 and U+0130 and treats a second segment with a non-ASCII character as the hidden folder; recorded in 9.6 Links and tested.
Checks: mise run rust:check exit 0 (2972 tests passed, 0 failed); mise run alz:check exit 0. rust:ci not run.

Last fixes before the end:
- S4 SPEC150 and SPEC120 are made at most once for a line as links and markers are read (no cap on findings for a run; that stays the owner's decision).
- S5 unit test on link_targets: overlapping openers make one target, for the ) and the > forms; the timed overlapping-target test runs at 200000 repeats.
Follow-ups, not fixed now:
- N4 look re-walks from the root for each probe, so a very deep folder chain makes each long link cost one openat per segment; cache parent handles later.
- N5 when the Windows reader is built, is_hidden must also treat 8.3 short names such as SCENAR~1, and a trailing dot or space, as the hidden folder.
Checks: mise run rust:check exit 0 (2974 tests passed, 0 failed); mise run alz:check exit 0. rust:ci not run. The security review passed, so AC3 is checked.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
alz spec lint merged in PR #130 (a53c5f1): SPEC1xx and SPEC9xx rules over the hub spec store, read through the repository-root capability, security-reviewed (denial-of-service paths fixed and verified on built binaries) and code-reviewed. Follow-ups N4 and N5 are in the notes.
<!-- SECTION:FINAL_SUMMARY:END -->
