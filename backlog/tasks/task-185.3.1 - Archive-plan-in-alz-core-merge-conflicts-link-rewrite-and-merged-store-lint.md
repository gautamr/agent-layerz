---
id: TASK-185.3.1
title: 'Archive plan in alz-core: merge, conflicts, link rewrite and merged-store lint'
status: Done
assignee:
  - '@implementer'
created_date: '2027-01-01T05:55:00Z'
updated_date: '2027-01-01T12:50:00Z'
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
TASK-185.3 is split in two (owner, 2027-01-01; decision-60). This part is the pure core of `alz spec archive` in alz-core: everything the command decides before it touches git or the disk, so the merge rules, the conflict rules and their laws are reviewed and tested apart from the effects. It reads the store through the SpecSource port and the old files through a history port, and returns a plan or a refusal. Spec: LAYERING-SPEC §9.6 "Archive" and the rule catalogue: SPEC112, SPEC131, SPEC182 and SPEC184 (the lint rules that refuse in step 1) and SPEC301 to SPEC307 (SPEC302 and SPEC306 decided through the history port and the count of pairs).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The archive plan merges the ADDED, MODIFIED and REMOVED requirements and elements of one change into spec.md and architecture.md bytes exactly as LAYERING-SPEC §9.6 "Archive" step 4 gives them, creating either file for a context that has none, with byte-identical output for the same inputs (unit and law tests in alz-core)
- [x] #2 It refuses with a rule id and no plan on any lint or design-gate error, a block that changed after its Based on commit (SPEC301, SPEC304, compared line by line without line ends and trailing blank lines, a block missing at the commit counting as changed), a file the history port cannot give (SPEC302), an existing archive folder (SPEC303) or a merged file that does not read back as planned (SPEC305), and returns only the findings of the first step that found errors; each rule has a test built from its catalogue example
- [x] #3 Relative link targets of the blocks it moves are rewritten to name the same repository path from specs/<context>/, and each error of the merged store, linted in memory, refuses with its own rule id and the words after the merge at a path and line that exist now, while errors in the folders of other open changes become notes (law tests)
- [x] #4 Law tests prove: merge then lint is clean outside the folders of other open changes, every byte outside the touched spans stays, removed ids stay recorded for lint, a modified element keeps its untouched citations, the history port is asked once per file and commit, and the work grows linearly with the store
- [x] #5 alz-core stays free of I/O, and the spec-coverage rows name their TASK-185.3.1 tests and stay planned for TASK-185.3.2
- [x] #6 The planned archive folder holds every file of the change byte for byte, so its REMOVED blocks and its Board line stay (law tests)
- [x] #7 SPEC306 refuses a change that needs more than 64 distinct (file, commit) history reads before the history port is asked, SPEC307 refuses a merged block that links into another open change, and a link into the change's own folder is rewritten to its archive path (rule and law tests)
- [x] #8 The merge applies the MODIFIED and REMOVED edits before it places the ADDED blocks, and SPEC305 checks the block order, each block's content and the fenced state of untouched lines (law tests: a REMOVED or MODIFIED last block with an ADDED one, a MODIFIED equal to the old content leaving the file byte-identical, a fence left open at the end of an ADDED block)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Spec and decisions
LAYERING-SPEC §9.6 "Archive" steps 1 to 7 and the order in which they stop: this task builds the plan they describe; the git call, the lock, the writes, the output and the command are TASK-185.3.2's. Also §9.6 "Links", "The living architecture", "Read limits", "Findings", "Limits" and the rule catalogue (SPEC112, SPEC131, SPEC144, SPEC150, SPEC182, SPEC184, SPEC301 to SPEC307, SPEC901 to SPEC904), and §10.3 "alz diff" for the patch. Decision-58 item 7, decision-59 item 4 and decision-60, items 1 to 7 (the owner's answers) and 8 to 15 (the review refinements of 2027-01-01). Builds on TASK-185.2 and TASK-185.15: survey, compare, gate_rules and the block, element, design and architecture parsers.

### Shape
Pure alz-core: no file system, process, environment or clock, and its clippy bans stay. The entry point is `archive(source, history, change, day) -> Result<ArchivePlan, ArchiveError>`. Nothing a user can see changes: TASK-185.3.2 wires it to git, the clock, the disk and the CLI. Unit and law tests use in-memory fakes of SpecSource and History.

### Types and states (crates/alz-core/src/spec/archive/)
- `UtcDay`: a real Gregorian day made from Unix seconds. The civil-from-days code moves from memory/migrate/report.rs to a shared core module that both use. `ArchiveName::new(UtcDay, &KebabName)` builds `<yyyy-mm-dd>-<change-id>`; today the type has only TryFrom<&str>.
- `LivingKind { Spec, Architecture }` and `LivingFile { context: ContextName, kind }` name the only files archive writes. Their paths, and those of `specs/changes/<id>/` and `specs/archive/<name>/`, are built from these typed names and fixed texts, never from file text; TASK-185.3.2's RepoRoot::archive takes the types, not paths.
- `Recorded<S: SpecSource>`: a SpecSource that keeps the Contents only of the files archive may write (the living files of the contexts the change names) and of the change's files, plus every Listing (decision-60 item 14, review note N8). Lint, the merge and TASK-185.3.2's write check use those bytes; the after-merge overlay reads every other file again through S.
- Spans: `Section` is a `## Requirements` section of spec.md or the `## Elements` section of architecture.md. A MODIFIED or REMOVED id's section is the one that holds its block, and the ADDED blocks go to the file's last section (decision-60 item 8). `BlockSpan { id, lines: Range<usize>, content_end }` runs from the heading to the next unfenced heading of level 1 to 3 or the end of its section; its content ends at its last line that is not blank. Each line keeps its byte range with its own line end, so a splice copies bytes. markdown.rs gains link_target_spans (byte ranges), and link_targets is built on it.
- `Delta<Id>`, the sum type TASK-185.15 asked for: `Added { id, heading, text: BlockText }`, `Modified { id, heading, based_on_line, based_on: CommitId, text: BlockText }`, `Removed { id, heading, based_on_line, based_on: CommitId }`; `based_on_line` is where SPEC302 and SPEC306 go. `BlockText` is the bytes the living file gets (§9.6 "Archive" 4): the content less its Based on and Was lines outside fenced code, each with the blank lines right after it, cut after its last line that is not blank, links rewritten, a final line feed. A REMOVED delta carries no text. CommitId gains as_str.
- `ChangeDeltas` holds the deltas by LivingFile, in file order; the context of a delta comes from its id's prefix through the README table. `HistoryNeeds` groups the MODIFIED and REMOVED deltas by distinct (LivingFile, CommitId) pair, in file and line order.
- The `History` port: `file_at(&mut self, commit: &CommitId, file: &LivingFile) -> Result<AtCommit, HistoryFailure>`, with `AtCommit = Text(String) | Unavailable(Why)`, Why one of exited non-zero, larger than 1 MiB, not UTF-8. Core asks once per pair of HistoryNeeds, compares every delta of that pair, and drops the text before it asks for the next pair; it never asks for a change that only adds or that is refused before step 3. `HistoryFailure` (not a repository, git missing, too old, timed out) ends the run without a plan.
- States, each reached only through the function before it, so no plan exists without its checks, and each step runs only when the one before found no error:
  1. `Checked = check(source, change, day)`: survey, compare and gate_rules(change, Gate::Design), which include the spec gate's rules (step 1); then SPEC306 on HistoryNeeds (more than 64 pairs) and SPEC303 on the Listing of specs/archive (step 2). No history is asked for.
  2. `Reconciled = reconcile(Checked, history)`: SPEC301, SPEC302 and SPEC304 (step 3).
  3. `ArchivePlan = merge(Reconciled)`: the two-pass merge, the link rewrite with SPEC307, the read-back (SPEC305) and the lint of the merged store (steps 4 to 7).
- `ArchivePlan { change: KebabName, target: ArchiveName, files: Vec<FilePlan { file: LivingFile, before: Option<String>, after: String }>, folder: FolderMove { files: BTreeMap<name, bytes> }, notes: Vec<Finding> }` offers patch() (the §10.3 diff of each file in path order and the two rename lines) and counts; `notes` are the after-merge findings in the folders of other open changes. `ArchiveError = NoSuchChange | Refused(Vec<Finding>) | Unreadable(SourceFailure) | History(HistoryFailure)`; findings are sorted and deduplicated as lint sorts them.
- `LineOrigin = Delta { path, line } | Before { line } | Added`, one per line of each merged file, so an after-merge finding is moved to a path and line that exist now (§9.6 "Archive" 6): a merged block's line to its line in deltas.md or design.md, another line to its line before the merge, a created file's heading to the file without a line, and a change file's line to its path under changes/.

### The merge, byte for byte (§9.6 "Archive" 4)
- Two passes per file, so no edit lands inside another (review B1). Pass 1, on the text as read: each MODIFIED id's old content is replaced by its BlockText, the blank lines after the old content staying; each REMOVED id's whole span goes, the blank lines after its content included. Spans are found once on the old text, and the edits go from the end of the file to its start, so no offset moves.
- Pass 2, on the text pass 1 leaves: the ADDED blocks, in delta order, each a blank line and its BlockText, after the last non-blank line of the file's last `## Requirements` (or `## Elements`) section, or after its heading when it has none; the section's blank lines before the next heading stay after them. The sections are found again on the pass-1 text.
- A missing file is created: `# <context> spec` or `# <context> architecture`, a blank line, the section heading, the blocks. A file without the heading gets a blank line, the heading and the blocks at its end.
- A file that does not end with a line feed gets one before anything is added at its end. Every line end archive adds is a line feed; the block's own lines keep their bytes, CR LF included.
- Because a BlockText ends at its last non-blank line, a MODIFIED delta equal to the old content leaves the file byte-identical, and archiving it adds no blank line (review S2).

### The link rewrite (§9.6 "Archive" 5, decision-60 items 1 and 9)
For each line of a BlockText outside fenced code, code spans included, each target that link_target_spans yields and lint checks (no scheme, not starting with `#`) is resolved with links::resolve from `specs/changes/<id>/`:
- a path inside the change's folder, or the folder itself, is mapped to the same path under `specs/archive/<name>/`;
- `specs/changes/` itself, another open change's folder or a path inside it is SPEC307 at the line in deltas.md or design.md;
- every other path stays.
The result is written relative to `specs/<context>/`: `..` per folder to climb, `.` for the folder itself, the fragment, a final `/` and the `<...>` form kept. Lint has already refused every target that does not resolve inside the repository (SPEC150), so only Inside and Root targets reach the rewrite. Reference links, autolinks and HTML stay as they are.

### Rules and refusals
- The steps stop at the first that finds an error, and only that step's findings are returned (§9.6 "Archive"; review note 13): step 1 (lint and the gate rules up to design, SPEC901 to SPEC904 included), step 2 (SPEC306, SPEC303), step 3 (SPEC301, SPEC302, SPEC304), then steps 4 to 6 together (SPEC305, SPEC307 and the after-merge errors). Warnings of step 1 are returned with a plan or a refusal and never refuse.
- SPEC301 and SPEC304 at the delta's heading line, SPEC302 at its Based on line, with the catalogue's messages. The comparison is decision-60 item 5: lines from heading to last non-blank line, each without its line end; a block missing at the commit is a conflict.
- SPEC306 (new, security S1): more than 64 distinct pairs in HistoryNeeds, counted in path order and then line order, at the Based on line of the first delta that needs the 65th pair, before the port is asked.
- SPEC303 at `specs/archive/<name>/` when the Listing of specs/archive holds that name.
- SPEC305 (decision-60 items 3 and 10): a merged file, read back with the lint parser, does not hold exactly the planned ids in order, a block's content is not its planned text (the BlockText, or the old content for an untouched block), a line outside the touched spans changes whether it is inside fenced code, or a fenced code block that a merged block opens does not close inside that block.
- SPEC307 (new, review S7): a merged block links to `specs/changes/` itself, into another open change's folder or to that folder.
- Lint of the merged store (decision-60 items 2 and 11): an overlay SpecSource over Recorded serves the merged texts (TooLarge above 1 MiB), the change's files at their archive path and nothing at their old path, listings that show a created file and the new archive folder, and every other file by reading it again. Lint runs on it without scope and without hidden scenarios. Each error outside the folders of other open changes refuses with its own rule id and its message followed by " after the merge" (a finding.rs variant, not text pasting), moved through LineOrigin; each error inside another open change's folder becomes a note in ArchivePlan.notes.
- Rule gains ArchiveConflict (SPEC301), BasedOnUnreadable (SPEC302), ArchiveExists (SPEC303), ElementConflict (SPEC304), MergeReadBack (SPEC305), HistoryCap (SPEC306) and LinkIntoOpenChange (SPEC307), with the catalogue's roles; the diagnostic_codes test keeps the catalogue and the enum in step.

### Laws the tests state
1. Byte-identical: the same store, history answers and day give the same ArchivePlan and patch.
2. Merge then lint is clean, apart from other open changes that modify or remove a block this change removes: a proptest over generated stores (one to three contexts, requirements and elements, random ADDED, MODIFIED and REMOVED, history equal to the current blocks). Whenever archive returns a plan, lint of the merged store has no error outside the folders of other open changes, and each merged file reads back as planned.
3. Every other byte stays: cutting the touched spans out of the old and the new text leaves equal bytes; a context the change does not touch is not in the plan.
4. Refusals: each of a lint error, SPEC112, SPEC131, SPEC182, SPEC184, SPEC301 to SPEC307 and an error of the merged store gives Refused and no plan, with the catalogue example message.
5. Removed ids stay recorded: after applying a plan that removes REQ-X and ARC-Y to the fake store, a change that adds REQ-X gets SPEC112 and one that adds ARC-Y gets SPEC182; the planned archive folder keeps the REMOVED blocks byte for byte.
6. The board pointer: the planned archive folder holds every file of the change byte for byte, its Board line included (SPEC135, SPEC136).
7. The architecture keeps untouched citations: untouched elements stay byte-identical, a MODIFIED element keeps every Addresses line its design wrote, and a created file has exactly the bytes §9.6 gives (both kinds).
8. Conflicts: the merge goes on exactly when each MODIFIED or REMOVED block at its commit equals its block now; a CR LF or trailing-blank difference is none; a block missing at the commit is SPEC301 or SPEC304; an Unavailable answer is SPEC302 on every block that needs the pair; a counting fake proves one question per distinct pair and none for an add-only change.
9. Links: a rewritten target resolves from the living file's folder to the same repository path the original named from the change folder, or for the change's own folder to the same path under the archive folder (a proptest over relative targets with `.`, `..`, fragments, a final `/` and `<...>`); a target into another open change is SPEC307; scheme, `#` and fenced targets are unchanged.
10. Line ends: a file without a final line feed gets one before appended text, separators are line feeds, and CR LF block lines are copied as they are.
11. Bounded work: doubling tests (blocks by contexts, long lines, many Based on commits up to the cap) grow linearly, and the diff stays within COST_CAP.
12. The last block (review B1): a spec.md whose last requirement is REMOVED, or MODIFIED, in the same change that ADDs one, with and without a following `## Notes` section, gives the bytes §9.6 states, lint clean and reads back as planned.
13. A MODIFIED delta equal to the old content leaves the file byte-identical, also after a Was line that ends the delta block (review S2).
14. A fence left open at the end of an ADDED block, with a `## Notes` section after the Requirements section, is SPEC305, and so are a merge that changes the fenced state of any untouched line (review S3) and a merged block whose fence closes only after the block (architecture note 1).
15. Several Requirements sections (review S4): a MODIFIED or REMOVED id in the first section is edited there, and the ADDED blocks go to the last.
16. Two open changes (review S6, architecture note 2): change A removes REQ-X and change B modifies it; A's plan succeeds with B's SPEC131 as a note after the merge, and lint of the merged store reports it as an error in B's folder. When A only modifies REQ-X, A's plan has no note, lint of the merged store is clean, and B's plan on that store is SPEC301.
17. Relocated findings (review S8): an after-merge error on a line of a merged block names that line of deltas.md or design.md; one on a line outside the blocks names its line before the merge.
18. The cap (security S1): 64 distinct pairs pass; 65 are SPEC306 at the Based on line of the first delta of the 65th pair in path and line order (a pair first needed in design.md after 64 in deltas.md names design.md), and the counting fake is asked nothing.
19. One step at a time: a store with a lint error and a conflict reports only the lint error, and the port is not asked; a conflict and a merged-store error report only the conflict.

### Untrusted input
Every file of specs/ is untrusted. T1 path traversal: every path is built from KebabName, ContextName (a README row that passed SPEC101), ArchiveName and fixed texts; no path is built from file text. T3 size and cost: 1 MiB per file and 10000 entries, linear parsers and byte-range splices, a merged file over 1 MiB refused (SPEC902 after the merge), the diff bounded by COST_CAP, at most 64 history reads (SPEC306) each capped at 1 MiB by the port and dropped after its comparison, and only the writable and change files kept in memory. A hostile link target cannot leave the repository, because lint refused it first and the rewrite only re-expresses Inside paths; one into another open change is refused (SPEC307). The patch text is escaped for the terminal by TASK-185.3.2's renderer (§9.6 "Archive": class 1 characters as `\u{XXXX}`, `\` as `\\`).

### Files
- crates/alz-core/src/spec/archive.rs and archive/{span.rs, delta.rs, needs.rs, link_rewrite.rs, history.rs, recorded.rs, merge.rs, read_back.rs, origin.rs, merged_store.rs, plan.rs, tests.rs, tests/laws.rs}.
- crates/alz-core/src/spec/{mod.rs, names.rs (ArchiveName::new, CommitId::as_str), markdown.rs (link_target_spans), rule.rs (SPEC301 to SPEC307), finding.rs (the after-merge message)}.
- A shared day module in alz-core (UtcDay; civil-from-days moved from memory/migrate/report.rs, whose tests stay green).
- docs/spec-coverage.md: the rows naming TASK-185.3.1 list their tests, and the §9.6 Links row leaves "Known differences"; the §9.6 Archive row stays planned for TASK-185.3.2's part.

### Checks
mise run rust:check, the spec_coverage and diagnostic_codes tests, then a code review in a fresh context. Criteria: #1 laws 1, 3, 7, 10, 12, 13 and 15; #2 laws 4, 8 and 19; #3 laws 2, 9, 16 and 17 and the after-merge tests; #4 laws 2, 3, 5 to 8 and 11; #5 the clippy bans and the coverage rows; #6 laws 5 and 6; #7 laws 9 and 18; #8 laws 12 to 14.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Pure plan in crates/alz-core/src/spec/archive/ (entry point archive(source, history, change, day)); typestate check, reconcile, merge, each step runs only when the one before found no error. Choices the spec left open: (1) Recorded prefetches the README and the change's files to learn which contexts' living files to keep, to bound memory; (2) a SPEC307 link is still rewritten to its true repository path, so the merged lint does not report SPEC150 twice; (3) step 4 to 6 findings (SPEC305, SPEC307, after-merge errors) are returned together; (4) Was: lines are stripped from ADDED text as well as MODIFIED; (5) MODIFIED equal to the old content is compared modulo a missing final line feed at end of file; (6) a file without the Requirements/Elements heading always gets a blank line and the heading appended; (7) a non-ASCII second path segment counts as possibly naming changes for SPEC307; (8) the lint has no warnings today, so step 1 warnings are empty. Growth laws (four times the input under eight times the time): blocks, links, contexts and open changes; isolated timings were linear (links 1000:21ms 16000:325ms). The in-memory test store now lists a folder without a walk of all nodes. AC #5 left open: the spec-coverage rows that name this task stay planned, because the command (TASK-185.3.2) is not built. No CHANGELOG line: nothing a user sees changes.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Built in PR #139: the pure archive plan in alz-core (merge, conflicts through the History port, SPEC301 to SPEC307, link rewrite, merged-store lint, escaped patch, typed handoff). Code review blocker (quadratic patch renderer) and security SHOULDs fixed; both re-reviews no blocker. Merged with the owner's approval on 2027-01-01. TASK-185.3.2 wires it to git, the disk and the CLI.
<!-- SECTION:FINAL_SUMMARY:END -->
