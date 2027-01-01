---
id: TASK-185.3.1
title: 'Archive plan in alz-core: merge, conflicts, link rewrite and merged-store lint'
status: To Do
assignee:
  - '@implementer'
created_date: '2027-01-01T05:55:00Z'
updated_date: '2027-01-01T06:00:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.2
  - TASK-185.15
parent_task_id: TASK-185.3
priority: medium
type: feature
ordinal: 356390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-185.3 is split in two (owner, 2027-01-01; decision-60). This part is the pure core of `alz spec archive` in alz-core: everything the command decides before it touches git or the disk, so the merge rules, the conflict rules and their laws are reviewed and tested apart from the effects. It reads the store through the SpecSource port and the old files through a history port, and returns a plan or a refusal. Spec: LAYERING-SPEC §9.6 "Archive" and the rule catalogue (SPEC301, SPEC303, SPEC304, SPEC305).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The archive plan merges the ADDED, MODIFIED and REMOVED requirements and elements of one change into spec.md and architecture.md bytes exactly as LAYERING-SPEC §9.6 "Archive" step 3 gives them, creating either file for a context that has none, with byte-identical output for the same inputs (unit and law tests in alz-core)
- [ ] #2 It refuses with a rule id and no plan on any lint or design-gate error, a block that changed after its Based on commit (SPEC301, SPEC304, compared line by line without line ends and trailing blank lines, a block missing at the commit counting as changed), a file the history port cannot give (SPEC302), an existing archive folder (SPEC303) or a merged file that does not read back as planned (SPEC305); each rule has a test built from its catalogue example
- [ ] #3 Relative link targets of the blocks it moves are rewritten to name the same repository path from specs/<context>/, and each error of the merged store, linted in memory, refuses with its own rule id and the words after the merge, errors in other open changes left out (law tests)
- [ ] #4 Law tests prove: merge then lint is clean, every byte outside the touched spans stays, removed ids stay recorded for lint, a modified element keeps its untouched citations, the history port is asked once per file and commit, and the work grows linearly with the store
- [ ] #5 alz-core stays free of I/O (its clippy bans pass), and the spec-coverage rows that name TASK-185.3.1 are covered
- [ ] #6 The planned archive folder holds every file of the change byte for byte, so its REMOVED blocks and its Board line stay (law tests)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Spec and decisions
LAYERING-SPEC §9.6 "Archive" steps 1 to 6: this task builds the plan they describe; the git call, the writes, the output and the command are TASK-185.3.2's. Also §9.6 "Links", "The living architecture", "Read limits", "Findings" and the rule catalogue (SPEC112, SPEC131, SPEC182, SPEC184, SPEC301 to SPEC305, SPEC901 to SPEC904), and §10.3 "alz diff" for the patch. Decision-58 item 7, decision-59 item 4 and decision-60, which settles the seven behaviours the first plan of TASK-185.3 asked about. Builds on TASK-185.2 and TASK-185.15: survey, compare, gate_rules and the block, element, design and architecture parsers.

### Shape
Pure alz-core: no file system, process, environment or clock, and its clippy bans stay. The entry point is `archive(source, history, change, day) -> Result<ArchivePlan, ArchiveError>`. Nothing a user can see changes: TASK-185.3.2 wires it to git, the clock, the disk and the CLI. Unit and law tests use in-memory fakes of SpecSource and History.

### Types and states (crates/alz-core/src/spec/archive/)
- `UtcDay`: a real Gregorian day made from Unix seconds. The civil-from-days code moves from memory/migrate/report.rs to a shared core module that both use. `ArchiveName::new(UtcDay, &KebabName)` builds `<yyyy-mm-dd>-<change-id>`; today the type has only TryFrom<&str>.
- `LivingKind { Spec, Architecture }` and `LivingFile { context: ContextName, kind }` name the only files archive writes. Each path is a SafeRelPath built from a grammar-checked name and a fixed text, never from file text.
- `Recorded<S: SpecSource>`: a SpecSource that keeps every Contents and Listing it returns, by path. Lint and the merge read through one Recorded, so both see the same bytes and each file is read once; TASK-185.3.2's write check compares the disk with these bytes.
- Spans: `Region` is the last `## Requirements` section of spec.md or the `## Elements` section of architecture.md. `BlockSpan { id, lines: Range<usize>, content_end }` runs from the heading to the next unfenced heading of level 1 to 3 or the end of the region; its content ends at its last line that is not blank. Each line keeps its byte range with its own line end, so a splice copies bytes. markdown.rs gains link_target_spans (byte ranges), and link_targets is built on it.
- `Delta<Id>`, the sum type TASK-185.15 asked for: `Added { id, heading, block: BlockText }`, `Modified { id, heading, based_on: CommitId, block: BlockText }`, `Removed { id, heading, based_on_line, based_on: CommitId }`. `RequirementDelta = Delta<ReqId>`, `ElementDelta = Delta<ElementId>`. `BlockText` is the bytes the living file gets (§9.6 "Archive" 3: no Based on or Was lines, links rewritten, a final line end). A REMOVED delta carries no text. CommitId gains as_str.
- `ChangeDeltas` holds the deltas by LivingFile, in file order; the context of a delta comes from its id's prefix through the README table.
- The `History` port: `file_at(&mut self, commit: &CommitId, file: &LivingFile) -> Result<AtCommit, HistoryFailure>`, with `AtCommit = Text(String) | Unavailable(Why)`, Why one of exited non-zero, larger than 1 MiB, not UTF-8. Core asks once for each distinct (file, commit) pair, in file and line order, and not at all for a change that only adds. `HistoryFailure` (git missing, too old, timed out) ends the run without a plan.
- States, each reached only through the function before it, so no plan exists without its checks:
  1. `Checked = check(source, change)`: survey, compare and gate_rules(change, Gate::Design), which include the spec gate's rules; every error of the store counts, and the hidden scenarios are not read.
  2. `Reconciled = reconcile(Checked, history)`: SPEC301, SPEC302 and SPEC304.
  3. `ArchivePlan = merge(Reconciled, day)`: the new texts, the link rewrite, SPEC303, the read-back (SPEC305) and the lint of the merged store.
- `ArchivePlan { change, target: ArchiveName, files: Vec<FilePlan { file, before: Option<String>, after: String }>, folder: FolderMove { from, to, files: BTreeMap<name, bytes> } }` offers patch() (the §10.3 diff of each file in path order and the two rename lines) and counts. `ArchiveError = NoSuchChange | Refused(Vec<Finding>) | Unreadable(SourceFailure) | History(HistoryFailure)`; findings are sorted and deduplicated as lint sorts them.

### The merge, byte for byte (§9.6 "Archive" 3)
- MODIFIED: the content of the old block is replaced by the BlockText; the blank lines after the old content stay.
- REMOVED: the whole span goes, the blank lines after its content included.
- ADDED: in delta order, each a blank line and its BlockText, after the last line of the region that is not blank, or after its heading when it has none; the region's blank lines before the next heading stay after them.
- A missing file is created: `# <context> spec` or `# <context> architecture`, a blank line, the section heading, the blocks. A file without the heading gets a blank line, the heading and the blocks at its end.
- A file that does not end with a line feed gets one before anything is added at its end. Every line end archive adds is a line feed; the block's own lines keep their bytes, CR LF included.
- Spans are found once on the old text, and the edits go from the end of the file to its start, so no offset moves.

### The link rewrite (§9.6 "Archive" 4, decision-60 item 1)
For each line of a BlockText outside fenced code, code spans included, each target that link_target_spans yields and lint checks (no scheme, not starting with `#`) is resolved with links::resolve from `specs/changes/<id>/` and written again relative to `specs/<context>/`: `..` per folder to climb, `.` for the folder itself, the fragment, a final `/` and the `<...>` form kept. Lint has already refused every target that does not resolve inside the repository (SPEC150), so only Inside and Root targets reach the rewrite. Reference links, autolinks and HTML stay as they are.

### Rules and refusals
- Step 1 is lint with every rule plus the gate rules up to design on the change; archive refuses on any error anywhere in the store, SPEC901 to SPEC904 included.
- SPEC301 and SPEC304 at the delta's heading line, SPEC302 at its Based on line, with the catalogue's messages. The comparison is decision-60 item 5: lines from heading to last non-blank line, each without its line end; a block missing at the commit is a conflict.
- SPEC303 at `specs/archive/<name>/` when the Listing of specs/archive holds that name.
- SPEC305 (new): a merged file, read back with the lint parser, does not hold exactly the planned ids in order.
- Lint of the merged store (decision-60 item 2): an overlay SpecSource over Recorded serves the merged texts (TooLarge above 1 MiB), the change folder at its archive path and nothing at its old path, and listings that show a created file and the new archive folder. Lint runs on it without scope and without hidden scenarios; each error outside the folders of other open changes refuses, with its own rule id and its message followed by " after the merge" (a finding.rs variant, not text pasting).
- Rule gains ArchiveConflict (SPEC301), BasedOnUnreadable (SPEC302), ArchiveExists (SPEC303), ElementConflict (SPEC304) and MergeReadBack (SPEC305), with the catalogue's roles; the diagnostic_codes test keeps the catalogue and the enum in step.

### Laws the tests state
1. Byte-identical: the same store, history answers and day give the same ArchivePlan and patch.
2. Merge then lint is clean: a proptest over generated stores (one to three contexts, requirements and elements, random ADDED, MODIFIED and REMOVED, history equal to the current blocks). Whenever archive returns a plan, lint of the merged store has no error and each merged file reads back as planned.
3. Every other byte stays: cutting the touched spans out of the old and the new text leaves equal bytes; a context the change does not touch is not in the plan.
4. Refusals: each of a lint error, SPEC112, SPEC131, SPEC182, SPEC184, SPEC301 to SPEC305 and an error of the merged store gives Refused and no plan, with the catalogue example message.
5. Removed ids stay recorded: after applying a plan that removes REQ-X and ARC-Y to the fake store, a change that adds REQ-X gets SPEC112 and one that adds ARC-Y gets SPEC182; the planned archive folder keeps the REMOVED blocks byte for byte.
6. The board pointer: the planned archive folder holds every file of the change byte for byte, its Board line included (SPEC135, SPEC136).
7. The architecture keeps untouched citations: untouched elements stay byte-identical, a MODIFIED element keeps every Addresses line its design wrote, and a created file has exactly the bytes §9.6 gives (both kinds).
8. Conflicts: the merge goes on exactly when each MODIFIED or REMOVED block at its commit equals its block now; a CR LF or trailing-blank difference is none; a block missing at the commit is SPEC301 or SPEC304; an Unavailable answer is SPEC302 on every block that needs the pair; a counting fake proves one question per distinct (file, commit) and none for an add-only change.
9. Links: a rewritten target resolves from the living file's folder to the same repository path the original named from the change folder (a proptest over relative targets with `.`, `..`, fragments, a final `/` and `<...>`); scheme, `#` and fenced targets are unchanged.
10. Line ends: a file without a final line feed gets one before appended text, separators are line feeds, and CR LF block lines are copied as they are.
11. Bounded work: doubling tests (blocks by contexts, long lines, many Based on commits) grow linearly, and the diff stays within COST_CAP.

### Untrusted input
Every file of specs/ is untrusted. T1 path traversal: every path is a SafeRelPath from KebabName, ContextName (a README row that passed SPEC101), ArchiveName and fixed texts; no path is built from file text. T3 size: 1 MiB per file and 10000 entries, linear parsers and byte-range splices, a merged file over 1 MiB refused (SPEC902 after the merge), the diff bounded by COST_CAP, the history text capped by the port. A hostile link target cannot leave the repository, because lint refused it first and the rewrite only re-expresses Inside paths. The patch text is stripped for the terminal by the existing render path (class 1).

### Files
- crates/alz-core/src/spec/archive.rs and archive/{span.rs, delta.rs, link_rewrite.rs, history.rs, recorded.rs, merge.rs, merged_store.rs, plan.rs, tests.rs, tests/laws.rs}.
- crates/alz-core/src/spec/{mod.rs, names.rs (ArchiveName::new, CommitId::as_str), markdown.rs (link_target_spans), rule.rs (SPEC301 to SPEC305), finding.rs (the after-merge message)}.
- A shared day module in alz-core (UtcDay; civil-from-days moved from memory/migrate/report.rs, whose tests stay green).
- docs/spec-coverage.md: the rows naming TASK-185.3.1 list their tests; the §9.6 Archive row stays planned for TASK-185.3.2's part.

### Checks
mise run rust:check, the spec_coverage and diagnostic_codes tests, then a code review in a fresh context. Criteria: #1 laws 1, 3, 7 and 10; #2 laws 4 and 8; #3 laws 2 and 9 and the after-merge tests; #4 laws 2, 3, 5 to 8 and 11; #5 the clippy bans and the coverage rows; #6 laws 5 and 6.
<!-- SECTION:PLAN:END -->
