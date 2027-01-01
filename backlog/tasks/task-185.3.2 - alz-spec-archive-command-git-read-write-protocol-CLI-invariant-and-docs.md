---
id: TASK-185.3.2
title: 'alz spec archive command: git read, write protocol, CLI, invariant and docs'
status: To Do
assignee:
  - '@implementer'
created_date: '2027-01-01T05:55:00Z'
updated_date: '2027-01-01T06:00:00Z'
labels:
  - area:rust
  - area:cli
dependencies:
  - TASK-185.3.1
parent_task_id: TASK-185.3
priority: medium
type: feature
ordinal: 357390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The second part of TASK-185.3 (decision-60): the effects and the command around the pure archive plan of TASK-185.3.1. It reads each file at its Based on commit with one hardened git call, takes the UTC day from the clock, writes the plan through the repository-root capability, and adds `alz spec archive` with its output and exit codes. It also changes the repository invariant in .layer/ to name the archive exception, which decision-58, decision-59 and decision-60 approve. Spec: LAYERING-SPEC §9.6 "Archive" (step 2, the writes, the git call and the output), §4.3, §4.5 and §10.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 `alz spec archive <id> [--dry-run]` prints the diff and the rename lines before it writes, writes through the repository-root capability only (everything checked first, files in path order, the folder move last, rewritten files keeping their permission bits), and --dry-run writes nothing (command tests compare the whole tree)
- [ ] #2 The Based on read is one `git cat-file blob --end-of-options <commit>:./specs/<context>/<file>` per file and commit through the git runner, with GIT_NO_REPLACE_OBJECTS=1 and GIT_NO_LAZY_FETCH=1 and at most 1 MiB read; an unknown commit, a missing file and a shallow or partial clone give SPEC302 (tests against a real repository)
- [ ] #3 A refusal changes no file; a write that fails part way reports the files already written and leaves the change open, and a second run refuses; output lines and exit codes follow LAYERING-SPEC §9.6 "Archive" (command tests)
- [ ] #4 The .layer/ invariant names the archive exception, mise run alz:build ran and mise run alz:check passes, and README, CHANGELOG, docs/target-facts.md and docs/spec-coverage.md match the command (the §9.6 Archive row covered)
- [ ] #5 A security review in a fresh context finds no blocker
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Spec and decisions
LAYERING-SPEC §9.6 "Archive" (step 2's git call, the writes, a failure part way, the output and the exit codes), §4.3 (the exception, "Links", "Writing"), §4.5, §6 "Git subprocesses", §9.4 (the identity-call environment), §10 (the archive row), §10.1 and §10.3 "alz diff". Decision-60; docs/target-facts.md §22 holds the git facts the read relies on. Builds on TASK-185.3.1, whose `archive` function and ArchivePlan this task wires.

### Shape
alz-io: SpecHistory, the History port over a new RepositoryCall::BlobAt, and RepoRoot::archive, the write protocol, with one new sys primitive. alz: the clock read once and turned into a UtcDay, `alz spec archive <id> [--dry-run]`, its output and exit codes. Docs and the .layer/ invariant.

### The git read (§9.6 "Archive", decision-60 item 6)
- `RepositoryCall::BlobAt { root, commit, file }` runs `git cat-file blob --end-of-options <commit>:./specs/<context>/<spec.md|architecture.md>` in the repository root, as an argument array with no shell. The commit is a CommitId (40 or 64 lower-case hex, checked by SPEC132 or SPEC180); the path is a ContextName and a fixed name. `<rev>:<path>` is a tree lookup, not a pathspec. The `./` form reads the path from the working directory, so a repository that is a folder of a larger work tree is read at its own path (target-facts §22).
- Through the §6 git runner: the git found once on PATH, 2.30 or later, no terminal, the 2 minute deadline, the whole process group ended. The environment is repository_environment (§9.4) plus GIT_NO_REPLACE_OBJECTS=1 and GIT_NO_LAZY_FETCH=1. cat-file blob reads no index and runs no filter, textconv, hook or pager.
- Standard output read up to 1048576 bytes: RepositoryCall gets a limit per call (today a fixed 64 KiB). More output, a non-zero exit or text that is not UTF-8 is AtCommit::Unavailable, so SPEC302. A git that cannot start or is too old is the error git of GitRunnerError::diagnostic; a timeout or I/O failure is the error git with `cannot read specs/<context>/<file> at <commit>: git did not finish within 120 seconds`; both exit 1 and write nothing. git's standard error is never printed.
- The runner is made only when the change has a MODIFIED or REMOVED block.

### Write protocol (RepoRoot::archive, crates/alz-io/src/fs/repo_root/archive.rs)
1. Check, writing nothing: each FilePlan with `before` is a regular file holding exactly those bytes (require_bytes, no link followed); each without `before` has nothing at its path; each file of the change folder holds the recorded bytes; `specs/archive/<name>` is absent. Any difference is RepoError::Changed: `changed since it was read; run alz spec archive again`, exit 1.
2. Files in path order: an existing file as a temporary file in its folder, synced, with FilePermissions::Kept(old mode less set-id and sticky bits), renamed over it; a new file through create_new (linked, never replacing), mode 0644.
3. The folder last: `specs/archive/` created when missing (0777 less the umask), then `move_child_folder_without_replacing(from_parent, from, to_parent, to)`, renameat_with NOREPLACE across two folder handles, falling back to renameat (which replaces only an empty folder) where the flag is unsupported, as rename_child_without_replacing does. The Windows seam gets the same uninhabited stub as its siblings.
- The folder move is the commit point; before it the change is open, and a rerun refuses (SPEC112, SPEC131, SPEC301). A failure part way is the error spec `cannot be written: <cause>` plus one `note [spec] <path>: written before the failure` per written file, exit 1. A killed run leaves `.alz-<pid>-<n>.tmp`, which lint reports as SPEC102.
- --dry-run builds and prints the plan and never calls RepoRoot::archive.

### Output and exit codes (§9.6 "Archive")
- Standard output on success and dry run: the §10.3 diff of each file in path order (a created file against empty text), `rename from specs/changes/<id>/`, `rename to specs/archive/<name>/`, then `spec archive: <id> archived to specs/archive/<name>/; <n> files changed`, or `spec archive: dry run; <id> would be archived to specs/archive/<name>/ and <n> files would change; nothing written` (file or files by count).
- A refusal: the findings on standard error in lint's format and order, then `spec archive: <id> refused with <e> findings; nothing written` on standard output (finding or findings), exit 1, no diff.
- Usage errors exit 2 with nothing on standard output: an id that is not kebab-case, one that names no open change (lint's message), an unknown option. The error git, the error spec and the write failures exit 1; an internal failure exits 70.

### Capabilities
- Read: the SpecReader of RepoRoot (no link followed, 1 MiB per file, 10000 entries), wrapped in Recorded.
- History: the GitRunner and the repository root path, for BlobAt only, made only when needed.
- Clock: the binary reads the system clock once (crates/alz/clippy.toml allows it) and turns it into a UtcDay; alz-core and alz-io stay without it.
- Write: RepoRoot::archive only, below specs/ only. No other capability writes.

### Laws the tests state
1. Byte-identical at command level: two copies of a fixture repository archive to trees equal byte for byte, with equal standard output, for a fixed day (an injected day in tests, the clock in the binary).
2. After a successful archive, `alz spec lint` exits 0.
3. A refusal changes no file: each refusal and every --dry-run leaves the whole tree equal before and after (tree compare), a file changed before the write check included.
4. Idempotent or refuses: a second run after success is the usage error for no open change (exit 2) and changes nothing; a run after a simulated part-way failure (planned files written, folder left) refuses with SPEC112, SPEC131 or SPEC301 and changes nothing.
5. Write protocol, in alz-io with a real ScratchDir: a file changed after the plan gives Changed and nothing is written; a link at specs/archive or at a folder above a written path is refused and nothing is written through it; an archive folder that appears after the check is not replaced; a rewritten file keeps its permission bits (0600 stays 0600); a failure after the first file reports that file and leaves the change open.
6. The git read, with a real repository in a ScratchDir (isolated HOME, GIT_CONFIG_NOSYSTEM): the blob at a commit is read; an unknown commit, a missing path, a tree path and a blob over 1 MiB are Unavailable; a store in a subfolder of the work tree is read through ./specs/; GIT_DIR and GIT_INDEX_FILE in alz's environment do not redirect the call; a shallow clone and a partial clone without the blob are Unavailable and fetch nothing.
7. Command tests (crates/alz/tests/spec_archive.rs, assert_cmd, a real git repository, Based on commits from git rev-parse): exit codes 0, 1 and 2 and which stream holds what; --dry-run; the usage errors; each catalogue example message of SPEC301 to SPEC305; a link rewritten in the diff.

### Untrusted input and threat cases for the security review
Untrusted: every file of specs/, the repository's .git/config and the history git gives.
- T2 links inside specs/: reads through the no-follow reader (SPEC901); writes through RepoRoot with O_NOFOLLOW folders and renames of entries; a link planted between check and write fails a check or an open; a change folder swapped for a link just before the rename moves the link, not its target.
- T3 size and cost: the blob capped at 1 MiB; at most one git call per distinct (file, commit), each under the deadline. A 1 MiB deltas.md can name thousands of commits: the reviewer judges whether a cap on distinct commits is needed.
- T4 git injection and configuration: no shell, hex after --end-of-options, grammar-checked names, §9.4's environment plus the two variables with GIT_DIR and its kin removed, no hook, filter, textconv, fsmonitor or pager, no git output printed.
- T5 TOCTOU: one recorded read, probes just before the writes, create by link, folder move with NOREPLACE; the window between the last probe and each rename is the same as build's and adopt's and needs a concurrent writer in the repository. A folder swapped above the root can at worst change a conflict answer and never leads to a write.
- T6 terminal and agents: findings print ids, paths and line numbers; the diff prints store text stripped (class 1).
- T7 permissions: kept modes, 0644 for created files, 0777 less the umask for a created folder.
- T8 protected paths: specs/** is protected from the build, not from archive; a repository's protected_paths do not stop archive. The review confirms this is acceptable.
- T9 temporary names never collide with store names and show as SPEC102 when left over.

### Docs, layer and release
- docs/LAYERING-SPEC.md: the planned marks of §9.6 ("Archive", "The living architecture", the intro), §4.3, §4.5 and the rule catalogue come off, and the §10 row moves to the table of built commands. docs/spec-coverage.md: the §9.6 Archive, The living architecture and Rule catalogue rows become covered with their tests.
- README.md (the command list) and CHANGELOG.md [Unreleased], whose line says CI needs the full history (fetch-depth 0).
- .layer/instructions/50-repo.md: replace "Never overwrite a file the tool did not generate." with "Never overwrite a file the tool did not generate, with one exception: `alz spec archive` rewrites `spec.md` and `architecture.md` files inside `specs/`, creates them for a context that has none, and moves change folders there; it refuses on any finding and prints the diff first (LAYERING-SPEC §4.3, §9.6 "Archive")." Then `mise run alz:build` (AGENTS.md and layer.lock change) and `mise run alz:check`.
- No layer format, generated file or lock changes for users: a minor release through TASK-185.12.

### Files
- crates/alz-io/src/git/{repository.rs (BlobAt, the stdout limit per call), runner.rs} and SpecHistory.
- crates/alz-io/src/fs/repo_root.rs and repo_root/archive.rs.
- crates/alz-io/src/sys.rs, sys/unix/change.rs, sys/windows/change.rs and sys/permissions.rs (move_child_folder_without_replacing, FilePermissions::Kept).
- crates/alz/src/cli.rs (SpecCommand::Archive, SpecArchiveArgs through parse_change, --dry-run), crates/alz/src/command/spec.rs, command/spec/archive.rs and the dispatch.
- crates/alz/tests/spec_archive.rs and fixtures/spec-archive/**, copied before use and never edited in place.
- docs/LAYERING-SPEC.md, docs/spec-coverage.md, CHANGELOG.md, README.md, .layer/instructions/50-repo.md, AGENTS.md and layer.lock (regenerated).

### Checks
mise run rust:check, the spec_coverage and diagnostic_codes tests, mise run alz:check, then a code review and a security review in fresh contexts. Criteria: #1 laws 1, 3 and 7; #2 law 6; #3 laws 3, 4, 5 and 7; #4 the docs and the alz:check run; #5 the security review.
<!-- SECTION:PLAN:END -->
