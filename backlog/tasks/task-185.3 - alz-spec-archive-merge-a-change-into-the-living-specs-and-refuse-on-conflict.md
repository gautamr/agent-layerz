---
id: TASK-185.3
title: 'alz spec archive: merge a change into the living specs and refuse on conflict'
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
updated_date: '2027-01-01T04:36:00Z'
labels:
  - area:rust
  - area:cli
dependencies:
  - TASK-185.2
  - TASK-185.15
parent_task_id: TASK-185
priority: medium
type: feature
ordinal: 343390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In the change model a living spec changes only when a finished change is archived. Merging deltas by hand drops or duplicates requirements and lets two changes overwrite each other, which is the spec-to-code drift the method exists to prevent.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz spec archive merges the ADDED, MODIFIED and REMOVED requirements of one change into its capability specs, with byte-identical output for the same inputs
- [ ] #2 It refuses, with a rule id and no file changed, when an ADDED id already exists, a MODIFIED or REMOVED id is missing, or a target requirement changed after the change was proposed
- [ ] #3 Removed ids stay recorded so lint refuses their reuse, and the archived change keeps a pointer to its board task
- [ ] #4 A dry run prints the merge without writing; writes go only through the repository-root capability; a security review finds no blocker
- [ ] #5 It merges the architecture deltas of the change's design.md into each context's specs/<context>/architecture.md, creating the file for a context's first element, and refuses with SPEC304 when an element changed after its Based on commit (decision-59)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Spec sections
LAYERING-SPEC §4.3 (the archive exception, "Links", "Writing", "Line ends"), §4.5 (`specs/**`), §6 "Git subprocesses", §9.4 (the environment of the identity calls), §9.6 "The spec store", "Untrusted content", "Markdown as alz reads it", "Requirement blocks", "Deltas", "Design", "Elements", "The living architecture", "Links", "Archive", "Read limits", "Findings" and the rule catalogue (SPEC112, SPEC131, SPEC182, SPEC184, SPEC301 to SPEC304, SPEC901 to SPEC904), §10 (the archive row), §10.1 (streams, exit codes, class 1) and §10.3 "alz diff" (the patch format archive reuses). Decisions 57, 58 (item 7) and 59 (item 4). It builds on TASK-185.2 and TASK-185.15: survey, compare, gate_rules and the block, element, design and architecture parsers.

The spec leaves seven behaviours open (Q1 to Q7 at the end). This plan takes the recommended answer of each; the PR writes the answers into §9.6, and the implementation waits for the owner on Q1 to Q3.

### Shape of the change
Part A, alz-core, pure: spans, the delta sum type, the conflict check through a history port, the merge, the read-back, the lint of the merged store and the diff. Part B, alz-io and alz: the git read, the clock, the write protocol, the command, the .layer/ invariant and the docs. Part A has no effect a user can see, so the work splits along this seam if one PR is too large (TASK-185.3.1 core, TASK-185.3.2 command).

### Types and states (crates/alz-core/src/spec/archive/)
- `UtcDay`: a real Gregorian day made from Unix seconds. The civil-from-days code moves from memory/migrate/report.rs to a shared core module that both use. `ArchiveName::new(UtcDay, &KebabName)` builds `<yyyy-mm-dd>-<change-id>`; today the type has only TryFrom<&str>.
- `LivingKind { Spec, Architecture }` and `LivingFile { context: ContextName, kind }` name the only files archive writes, `specs/<context>/spec.md` and `specs/<context>/architecture.md`. Each is built as a SafeRelPath from a grammar-checked name and a fixed text, never from file text.
- `Recorded<S: SpecSource>` is a SpecSource that keeps every Contents and Listing it returns, by path. Lint and the merge read through one Recorded, so both see the same bytes and each file is read once. The write step compares the disk with these bytes.
- Spans: `Region` is the `## Requirements` section of spec.md (the last one when the file has several) or the `## Elements` section of architecture.md. `BlockSpan { id, lines: Range<usize>, content_end }` runs from the heading to the next unfenced heading of level 1 to 3 or the end of the region; its content ends at its last line that is not blank. Each line keeps its byte range with its own line end, so a splice copies bytes. markdown.rs gains link_target_spans (byte ranges), and link_targets is built on it.
- `Delta<Id>` is the sum type TASK-185.15 asked for:
  - `Added { id, heading, block: BlockText }`;
  - `Modified { id, heading, based_on: CommitId, block: BlockText }`;
  - `Removed { id, heading, based_on_line, based_on: CommitId }`.
  `RequirementDelta = Delta<ReqId>` and `ElementDelta = Delta<ElementId>`. `BlockText` is the bytes the living file gets: the block from its heading to its last line that is not blank, without its Based on line and its Was lines (each taking the blank lines right after it), with its links rewritten (Q1), and ending with a line end. A REMOVED delta carries no text and no citations. Lint has already checked Was and Reason (SPEC133, SPEC180), and both stay in the archived files. CommitId gains as_str.
- `ChangeDeltas` holds the deltas by LivingFile, in file order. The context of each delta comes from its id's prefix through the README table.
- The `History` port (in the manner of SpecSource): `file_at(&mut self, commit: &CommitId, file: &LivingFile) -> Result<AtCommit, HistoryFailure>`, with `AtCommit = Text(String) | Unavailable(Why)`. Why is one of: exited non-zero, larger than 1 MiB, not UTF-8. Core asks once for each distinct (file, commit) pair, in file and line order.
- States. Each is reached only through the function before it, so a plan cannot exist without its checks:
  1. `Checked = check(source, change)`: survey, compare and gate_rules(change, Gate::Design), which include the spec gate's rules. Every finding of the store counts: there is no --change filter, and the hidden scenarios are not read. Any error is a refusal.
  2. `Reconciled = reconcile(Checked, history)`: SPEC301, SPEC302 and SPEC304.
  3. `ArchivePlan = merge(Reconciled, day)`: the new texts, SPEC303, the read-back (SPEC305) and the lint of the merged store.
- `ArchivePlan { change, target: ArchiveName, files: Vec<FilePlan { file, before: Option<String>, after: String }>, folder: FolderMove { from, to, files: BTreeMap<name, bytes> } }` offers patch() (the rendered diff) and counts. The entry point is `archive(source, history, change, day) -> Result<ArchivePlan, ArchiveError>`, where `ArchiveError = NoSuchChange | Refused(Vec<Finding>) | Unreadable(SourceFailure) | History(HistoryFailure)`. Findings are sorted and deduplicated as lint sorts them.

### The merge, byte for byte (the PR writes this into §9.6 "Archive" 3)
- MODIFIED: the content of the old block is replaced by the BlockText. The blank lines after the old content stay.
- REMOVED: the whole span goes, the blank lines after its content included.
- ADDED: in delta order, each block is a blank line followed by its BlockText. They are inserted after the last line of the region that is not blank, or after the region's heading when it has no such line. The region's blank lines before the next heading stay after them.
- architecture.md works the same under `## Elements`. A new file is `# <context> architecture`, a blank line, `## Elements`, then the blocks as above. A file without `## Elements` gets a blank line, the heading and the blocks at its end. spec.md follows the same rules (Q4), with `# <context> spec` and `## Requirements`.
- A file that does not end with a line feed gets one before anything is added at its end. Every line end that archive adds is a line feed. The block's own lines keep their bytes, CR LF included. Nothing else changes: prose, the other blocks and every byte outside the touched spans are copied.
- Spans are found once on the old text, and the edits are applied from the end of the file to its start, so no offset moves.

### Rules and refusals
- Step 1 is lint, with every rule, plus the gate rules up to design on the change (SPEC112, SPEC182, SPEC131 and SPEC184 among them). Archive refuses on any error anywhere in the store (§9.6 "Archive" 1). SPEC901 to SPEC904 refuse too, because the rules that need those files are undecided.
- SPEC301 (requirement) and SPEC304 (element) go at the delta's heading line, and SPEC302 at its Based on line, with the catalogue's example messages. The comparison follows Q5.
- SPEC303 goes at `specs/archive/<name>/`.
- SPEC305 is new (Q3): a merged file, read back with the lint parser, does not hold exactly the planned ids in order: the old ids without the REMOVED ones, the MODIFIED ones in place, and the ADDED ones at the end in delta order.
- Lint of the merged store (Q2): an overlay SpecSource over Recorded serves the merged texts (TooLarge above 1 MiB). It serves the change folder at its archive path and nothing at its old path, and its listings show a created file and the new archive folder. Lint runs on it without scope and without hidden scenarios. Each error outside the folders of other open changes refuses the run, with its own rule id and its message followed by " after the merge".
- Rule gains ArchiveConflict (SPEC301), BasedOnUnreadable (SPEC302), ArchiveExists (SPEC303), ElementConflict (SPEC304) and MergeReadBack (SPEC305), with the catalogue's roles.

### The git read of a file at its Based on commit
- A new typed call, `RepositoryCall::BlobAt { root, commit, file }`, runs `git cat-file blob --end-of-options <commit>:./specs/<context>/<spec.md|architecture.md>` in the repository root. The arguments are an array, and there is no shell.
  - The commit is a CommitId: 40 or 64 lower-case hexadecimal digits, which SPEC132 and SPEC180 checked. It never starts with `-` or `:`.
  - The path is a ContextName and a fixed name. `<rev>:<path>` is a tree lookup, not a pathspec, so no pathspec magic applies.
  - The `./` form makes git read the path relative to the working directory, the repository root. So a store whose repository is a folder of a larger git work tree is read at its own path. SMOKE run on git 2.50.1: from a subfolder, `HEAD:./f` resolves against the working directory and `HEAD:f` against the top of the work tree. A missing path or an unknown commit exits 128 with nothing on stdout, and a tree path exits 128 with "bad file". `--end-of-options` is accepted on either side of `blob`. The PR records these as a target-facts section.
- The call goes through the git runner of §6: the git found once on PATH, version 2.30 or later, no terminal, the 2-minute deadline, and the whole process group ended. The environment is repository_environment (§9.4) plus GIT_NO_REPLACE_OBJECTS=1 and GIT_NO_LAZY_FETCH=1 (Q6). cat-file blob reads no index (so no core.fsmonitor) and runs no filter, textconv, hook or pager.
- Standard output is read up to 1048576 bytes. RepositoryCall gets a limit per call; today it is a fixed 64 KiB.
  - More output, a non-zero exit or output that is not UTF-8 is AtCommit::Unavailable, and so SPEC302 on every block that needs that (file, commit).
  - A git that cannot start or is older than 2.30 gives the error git of GitRunnerError::diagnostic. A timeout or an I/O failure gives the error git with `cannot read specs/<context>/<file> at <commit>: git did not finish within 120 seconds`. Either way the exit is 1 and nothing is written.
  - git's standard error is never printed, and its standard output is only compared.
- The runner is made only when the change has a MODIFIED or REMOVED block. A change that only adds needs no git.

### Write protocol (RepoRoot::archive, crates/alz-io/src/fs/repo_root/archive.rs)
The protocol has three steps: check everything, then write the files, then move the folder last.
1. Check, writing nothing:
   - each FilePlan with `before` is a regular file that holds exactly those bytes (require_bytes, no link followed);
   - each FilePlan without `before` has nothing at its path;
   - each file of `specs/changes/<id>/` holds the bytes the plan read;
   - `specs/archive/<name>` is absent.
   Any difference is RepoError::Changed, with nothing written and exit 1 (`changed since it was read; run alz spec archive again`).
2. Files, in path order:
   - an existing file is written as a temporary file in its folder, synced, given the old file's permission bits (Q7) and renamed over it. This is write_file with a kept mode, through a new FilePermissions::Kept(mode) without the set-id and sticky bits;
   - a new file goes through create_new: a temporary file linked to its name, which fails when anything is there.
   Each file is then either whole or as it was.
3. The folder, last: `specs/archive/` is made when missing (0777 less the umask). Then `specs/changes/<id>` is renamed to `specs/archive/<name>` by a new sys primitive, move_child_folder_without_replacing(from_parent, from, to_parent, to). It uses renameat_with NOREPLACE across the two folder handles. A file system without the flag falls back to renameat, which replaces only an empty folder, as rename_child_without_replacing does today. The Windows seam gets the same uninhabited stub as its siblings.
- The folder move is the commit point. Until it happens, the change is still open, and a rerun refuses because the merged ids are already in the living files (SPEC112 for ADDED, SPEC131 for REMOVED, SPEC301 for MODIFIED). A failure part way can therefore never merge twice.
- A failure part way gives the error spec at the path, `cannot be written: <cause>`, and one `note [spec] <path>: written before the failure` for each file already written, with exit 1. The change stays open, and git restores the written files.
- A process killed between writing and renaming a temporary file leaves `.alz-<pid>-<n>.tmp` in the folder, which lint then reports as SPEC102.
- --dry-run makes and prints the plan and never calls RepoRoot::archive.

### Laws the tests state
1. Byte-identical: the same store, history answers and day give the same ArchivePlan and patch. At command level, two copies of a fixture repository archive to trees whose files are equal byte for byte, with equal standard output.
2. Merge then lint is clean: a proptest over generated stores (one to three contexts, requirements and elements, random ADDED, MODIFIED and REMOVED, history equal to the current blocks). Whenever archive returns a plan, lint of the merged store has no error, and each merged file reads back as planned. At command level, `alz spec lint` exits 0 after archive.
3. Every other byte stays: cutting the touched spans out of the old and the new text leaves equal bytes. Prose before, between and after the regions is kept byte for byte, and a context the change does not touch is not in the plan.
4. A refusal changes no file: each refusal leaves the whole tree equal before and after (tree compare), and so does every --dry-run. The refusals: a lint error, SPEC112, SPEC131, SPEC182, SPEC184, SPEC301 to SPEC305, an error of the merged store, and a file changed before the write check.
5. Idempotent, or refuses: a second run after success is the usage error `no open change` (exit 2) and changes nothing. A run after a part-way failure refuses with SPEC112, SPEC131 or SPEC301 and changes nothing. The test simulates that failure by writing the planned files and leaving the folder.
6. Removed ids stay recorded: after archiving a change that removes REQ-X and ARC-Y, a change that adds REQ-X gets SPEC112 and one that adds ARC-Y gets SPEC182, from lint and from archive. The archived deltas.md and design.md keep their REMOVED blocks byte for byte.
7. The board pointer: every archived folder holds the Board line of its proposal.md, or on the fast lane of its deltas.md, which lint required (SPEC135, SPEC136).
8. The architecture keeps untouched citations: elements the change does not touch stay byte-identical, and a MODIFIED element keeps every Addresses line its design wrote, citations of untouched requirements included. A created architecture.md has exactly the bytes §9.6 gives.
9. Conflicts: the merge goes on exactly when each MODIFIED or REMOVED block at its Based on commit equals its block now (Q5).
   - A difference only in CR LF or in trailing blank lines is no conflict.
   - A block missing at the commit is SPEC301 or SPEC304.
   - An Unavailable answer is SPEC302 on every block that needs that pair.
   - A counting fake proves the port is asked once for each distinct (file, commit).
10. Links (Q1): a rewritten target resolves from the living file's folder to the same repository path that the original named from the change folder (a proptest over relative targets with ., .. and fragments). Targets with a scheme or starting with #, and fenced lines, are left unchanged.
11. Line ends: a file without a final line feed gets one before appended text, separators are line feeds, and block lines with CR LF are copied as they are.
12. Bounded work: doubling tests (blocks × contexts, long lines, many Based on commits) grow linearly, and the diff stays within COST_CAP.
13. Write protocol, in alz-io with a real ScratchDir:
   - a file changed after the plan gives Changed, and nothing is written;
   - a link at specs/archive, or at a folder above a written path, is refused and nothing is written through it;
   - an archive folder that appears after the plan is not replaced;
   - a rewritten file keeps its permission bits;
   - a write failure after the first file reports that file and leaves the change open.
14. The git read, in alz-io with a real repository in a ScratchDir (isolated HOME, GIT_CONFIG_NOSYSTEM):
   - the blob at a commit is read;
   - an unknown commit, a missing path and a blob over 1 MiB are Unavailable;
   - a store in a subfolder of the work tree is read through ./specs/;
   - GIT_DIR and GIT_INDEX_FILE in alz's environment do not redirect the call.
15. Command tests (crates/alz/tests/spec_archive.rs, assert_cmd, a real git repository, Based on commits from git rev-parse):
   - exit codes 0, 1 and 2, and which stream holds what;
   - --dry-run;
   - the usage errors;
   - each catalogue example message of SPEC301 to SPEC305.

### Capabilities
- Read: the SpecReader of RepoRoot (no link followed, 1 MiB per file, 10000 entries), wrapped in Recorded.
- History: the GitRunner and the repository root path, for BlobAt only, made only when needed.
- Clock: the binary reads the system clock once (crates/alz/clippy.toml allows it) and turns it into a UtcDay. alz-core stays without a clock.
- Write: RepoRoot::archive only, below specs/ only, through the repository-root capability. No other capability writes.

### Untrusted input, and the threat cases for the security review
The untrusted inputs are every file of specs/ (anyone who can open a pull request writes them), the repository's .git/config and the history git gives.
- T1 Path traversal: the change id is a KebabName from the command line, a context is a ContextName from a README row that passed SPEC101, and the archive name is a UtcDay plus a KebabName. Every path is a SafeRelPath built from these and fixed texts, so no .., /, .git or absolute path can appear. A prefix without a row is refused by SPEC113 or SPEC183. Check that no path is built from file text.
- T2 Links inside specs/:
  - every read goes through the no-follow reader (SPEC901 refuses);
  - every write goes through RepoRoot: each folder is opened with O_NOFOLLOW, and a rename acts on the entry, never through it;
  - a link planted at specs/archive, at specs/<context>, at a written file or at the change folder between the check and the write fails a check or an open, and nothing is written through it;
  - if the change folder is swapped for a link just before the rename, the rename moves the link itself, not its target.
- T3 Huge or hostile files:
  - 1 MiB per file and 10000 entries, linear parsers and splices by byte range;
  - a merged file over 1 MiB is refused after the merge (SPEC902), and the diff is bounded by COST_CAP;
  - the git blob is capped at 1 MiB;
  - git calls are at most one per MODIFIED or REMOVED block, each under the 2-minute deadline. A 1 MiB deltas.md can hold thousands of blocks, so the reviewer should judge whether a cap is needed.
- T4 Git argument injection and configuration:
  - there is no shell, the commit is hex placed after --end-of-options, and the path names are grammar-checked;
  - the environment is §9.4's plus the two variables of Q6, and GIT_DIR and the other variables that point git elsewhere are removed;
  - the call runs no hook, filter, textconv, fsmonitor or pager, and neither of git's output streams is printed.
- T5 TOCTOU:
  - lint and the merge read the same recorded bytes, and the write step probes each path and each change file again just before it writes;
  - new files are created by link, which replaces nothing, and the folder moves with NOREPLACE;
  - a window remains between the last probe and each rename, as in build and adopt. Using it needs a concurrent writer in the repository, which is outside the threat model;
  - git is started with the root's path, as the §9.4 calls are. A folder swapped above the root could point git at another repository, which can at worst change a conflict answer and never leads to a write.
- T6 Terminal and agents: findings print only ids, paths and line numbers. The diff prints store text stripped (class 1), so no escape sequence reaches the terminal. A format character (bidi) is written to the file but not shown in the diff. The diff is repository text an agent reads, the same text as in the files.
- T7 Permissions: a rewritten file keeps its mode (Q7), so a private file never becomes world-readable. A created file is 0644, and a created folder is 0777 less the umask.
- T8 Protected paths: specs/** is protected from the build, not from archive, and a repository's protected_paths entries do not stop archive. The review should confirm this is acceptable.
- T9 Temporary names (.alz-<pid>-<n>.tmp) are never kebab names, so they cannot collide with store files, and a leftover one shows as SPEC102.

### User-facing output and exit codes
- Usage: `alz spec archive <id> [--dry-run]`. `<id>` is parsed as a KebabName.
- Standard output, on success and on a dry run:
  - for each file, in path order, the unified diff of §10.3 (`--- a/<path>` and `+++ b/<path>`; a created file is compared with empty text);
  - then `rename from specs/changes/<id>/` and `rename to specs/archive/<name>/`;
  - then one summary line: `spec archive: <id> archived to specs/archive/<name>/; <n> files changed`, or with --dry-run `spec archive: dry run; <id> would be archived to specs/archive/<name>/ and <n> files would change; nothing written` (file or files by the count).
- A refusal prints the findings on standard error, in lint's format and order, then `spec archive: <id> refused with <e> findings; nothing written` on standard output, and exits 1. No diff is printed.
- Usage errors exit 2 with nothing on standard output: an id that is not kebab-case, one that names no open change (`no open change <id> in specs/changes/`, as lint says it), and an unknown option.
- The other failures exit 1: the error git, the error spec `cannot be read: <cause>` and the write failure above. An internal failure exits 70.
- No layer format, generated file or lock changes. The command is new, so it needs a minor release (TASK-185.12) and a CHANGELOG line. CI runs of archive need the full history (fetch-depth 0), or the Based on commits are SPEC302: the PR says so in the CHANGELOG line and the spec.

### Spec and docs in the same PR
- §9.6 "Archive": the byte rules above; Q1 to Q7 as the owner answers them; the git call (./, --end-of-options, the environment, 1 MiB, how it fails); the write protocol and a failure part way; the output lines. The planned marks go in the §9.6 heading and intro, "The living architecture", §4.3, §4.5 and §10, where the archive row moves into the table of built commands.
- The rule catalogue: SPEC302 also covers a file over 1 MiB at the commit; a SPEC305 row (Q3).
- §9.4: BlobAt joins the calls that read no index.
- docs/spec-coverage.md: the rows for §9.6, Archive, The living architecture and the Rule catalogue become covered. Every new bold lead needs a row; run `cargo test -p alz-test-support --test spec_coverage` after each spec edit.
- docs/target-facts.md: a new section with the git facts archive relies on, with the SMOKE evidence above.
- CHANGELOG.md [Unreleased], and the command list in README.md.
- The .layer/ invariant: in .layer/instructions/50-repo.md, replace "Never overwrite a file the tool did not generate." with "Never overwrite a file the tool did not generate, with one exception: `alz spec archive` rewrites `spec.md` and `architecture.md` files inside `specs/`, creates them for a context that has none, and moves change folders there; it refuses on any finding and prints the diff first (LAYERING-SPEC §4.3, §9.6 "Archive")." If the owner declines Q4, the text says it creates only architecture.md. Then run `mise run alz:build` (AGENTS.md and layer.lock change) and `mise run alz:check`.
- After the owner answers, record the answers with backlog decision create, or as an amendment note on decision-59 item 4, and link the decision from this task.

### Files
- crates/alz-core/src/spec/archive.rs and archive/{span.rs, delta.rs, link_rewrite.rs, history.rs, recorded.rs, merge.rs, merged_store.rs, plan.rs, tests.rs, tests/laws.rs}.
- crates/alz-core/src/spec/{mod.rs (exports), names.rs (ArchiveName::new, CommitId::as_str), markdown.rs (link_target_spans), rule.rs (SPEC301 to SPEC305), finding.rs (the after-merge message)}, with survey, cross and gate_rules reused as they are.
- crates/alz-core: a shared day module (UtcDay, civil-from-days moved from memory/migrate/report.rs), and git/environment.rs (the environment of BlobAt).
- crates/alz-io/src/git/{repository.rs (BlobAt, the stdout limit per call), runner.rs}, and SpecHistory, the implementation of History.
- crates/alz-io/src/fs/repo_root.rs and repo_root/archive.rs.
- crates/alz-io/src/sys.rs, sys/unix/change.rs, sys/windows/change.rs and sys/permissions.rs (move_child_folder_without_replacing, FilePermissions::Kept).
- crates/alz/src/cli.rs (SpecCommand::Archive, SpecArchiveArgs with the positional id through parse_change, and --dry-run), crates/alz/src/command/spec.rs, command/spec/archive.rs and the dispatch.
- Tests: crates/alz/tests/spec_archive.rs and fixtures/spec-archive/**, copied before use and never edited in place.
- Docs and layer: docs/LAYERING-SPEC.md, docs/spec-coverage.md, docs/target-facts.md, CHANGELOG.md, README.md and .layer/instructions/50-repo.md, with AGENTS.md and layer.lock regenerated by mise run alz:build.

### Checks and criteria
- Checks: mise run rust:check, the spec_coverage and diagnostic_codes tests, mise run alz:check, then a code review and a security review in fresh contexts (criterion 4).
- Criteria:
  - #1: laws 1 to 3 and 8;
  - #2: laws 4 and 9, and the rule tests;
  - #3: laws 6 and 7;
  - #4: law 4 for the dry run, laws 13 and 14, and the security review;
  - #5: law 8, the SPEC304 tests, the created-file bytes, and the gate rules of step 1.

### Owner questions (this plan takes the recommended answer)
- Q1 Links in merged blocks. A block moves from specs/changes/<id>/ (two folders below specs) to specs/<context>/ (one folder below), so a relative link that resolves from the delta no longer resolves from the living file. Every element that links its decision record, which "Elements" expects, would then be refused by SPEC150 after the merge, or archived with a broken link.
  - Recommended: archive rewrites each relative inline link target of a merged block so that it names the same repository path from the living file's folder. This covers the targets lint checks, outside fenced code, and keeps fragments and the <...> form.
  - Alternatives: lint reads the links of delta blocks relative to the living file, which breaks the links in the change folder's own view; or relative links in blocks are forbidden.
- Q2 Lint of the merged store. Some errors appear only after the merge: an intake file or a link that names a requirement the change removes (SPEC144), a link into the moved change folder (SPEC150), a merged file over 1 MiB (SPEC902).
  - Recommended: lint the merged store in memory and refuse on each such error, reported with its own rule id and "after the merge". Errors in other open changes are not reported, because their own archive finds them (SPEC131, SPEC301).
  - Alternative: leave these errors to the next lint run, which makes law 2 false in those cases.
- Q3 A new rule, SPEC305. spec.md and deltas.md have no rule that a fenced code block must close, so an open fence in a delta block, or at the end of a Requirements section, would hide later blocks after the merge, and requirements would be lost silently.
  - Recommended: SPEC305 (archive, author), which refuses when a merged file does not read back with exactly the planned blocks, plus a follow-up task for a lint rule that fences in deltas.md and spec.md close inside their block, as decision-59 did for elements.
- Q4 A context without spec.md, or a spec.md without `## Requirements`. §9.6 says what happens only for architecture.md.
  - Recommended: mirror it. Archive creates spec.md as `# <context> spec`, a blank line, `## Requirements`, a blank line and the blocks, or appends the heading. This widens the exception to creating spec.md.
  - Alternative: refuse with a new rule.
- Q5 What "differs" means for SPEC301 and SPEC304.
  - Recommended: compare the lines of the block from its heading to its last line that is not blank, each without its line end. A CR LF checkout and trailing blank lines are then not conflicts, and a block missing at the Based on commit counts as changed.
  - Alternative: compare exact bytes, which gives false conflicts on Windows checkouts and whenever a later block is added after this one.
- Q6 The git call. §9.6 writes `<commit>:specs/<context>/<file>` with §9.4's environment.
  - Recommended: `cat-file blob --end-of-options <commit>:./specs/…` in the repository root (correct when the repository is a folder of a larger work tree), with GIT_NO_REPLACE_OBJECTS=1 and GIT_NO_LAZY_FETCH=1 added. Then no replace ref swaps the old blob, and no partial clone reaches the network. A shallow or partial clone that lacks the blob gets SPEC302.
- Q7 The mode of a rewritten file.
  - Recommended: keep the old file's permission bits, because 0644, as the build writes, would make a private file world-readable.
  - Alternative: 0644, as the build does.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-28 (owner, through TASK-185.1; decision-58): alz spec archive may rewrite spec.md and move change folders, only inside specs/, refusing on conflict and printing the diff before it writes. LAYERING-SPEC §4.3, §4.5 and §9.6 "Archive" state this as the one exception to never overwriting a file alz did not generate. The repository invariant "Never overwrite a file the tool did not generate" (AGENTS.md Invariants, generated from .layer/) changes with this task: add the archive exception to the .layer/ source and rebuild with mise run alz:build in the same pull request.

2026-12-31 (TASK-185.13, decision-59): archive also merges the architecture deltas of design.md (## Architecture ADDED, MODIFIED and REMOVED, element blocks ARC-<PREFIX>-<number>) into specs/<context>/architecture.md under ## Elements, the same way as requirement deltas, without their Based on and Was lines. It creates the file for a context's first element, as LAYERING-SPEC §9.6 "Archive" gives its bytes. It reads architecture.md at each element's Based on commit with the same hardened git cat-file call, and a changed element is SPEC304 (role architect). Before writing it runs the design gate's rules SPEC170, SPEC173 and SPEC174 on the change, and SPEC182 and SPEC184 for elements. The archive exception now covers architecture.md too, still only inside specs/: update the .layer/ invariant text accordingly. Depends on TASK-185.15 for the element parser.

2026-12-31 (review of PR #132, decision-59): before writing, archive runs every lint rule and, on the change, the rules of --gate design, those of the spec gate included (SPEC121, SPEC136, SPEC146, SPEC170, SPEC173, SPEC174). A modified element keeps its Addresses lines of requirements the change does not touch (SPEC175 allows them). A file that does not end with a line feed gets one before archive adds anything at its end. SPEC180 checked the element's Based on commit, which is what makes it safe as a git argument.
<!-- SECTION:NOTES:END -->
