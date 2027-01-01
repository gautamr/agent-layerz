---
id: TASK-185.3.2
title: 'alz spec archive command: git read, write protocol, CLI, invariant and docs'
status: In Progress
assignee:
  - '@implementer'
created_date: '2027-01-01T05:55:00Z'
updated_date: '2027-01-01T13:27:00Z'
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
- [x] #1 `alz spec archive <id> [--dry-run]` prints the diff and the rename lines after its checks and before it writes, writes through the repository-root capability only (everything checked first, files in path order, the folder move last, rewritten files keeping their permission bits), and --dry-run writes nothing (command tests compare the whole tree)
- [x] #2 The Based on read is one `git cat-file blob --end-of-options <commit>:./specs/<context>/<file>` per file and commit through the git runner, with GIT_NO_REPLACE_OBJECTS=1 and GIT_NO_LAZY_FETCH=1 and at most 1 MiB read; an unknown commit, a missing file and a shallow or partial clone give SPEC302 (tests against a real repository)
- [x] #3 A refusal changes no file; a write that fails part way is undone and leaves the change open, and a run after a killed run refuses; output lines and exit codes follow LAYERING-SPEC §9.6 "Archive" (command tests)
- [x] #4 The .layer/ invariant names the archive exception, mise run alz:build ran and mise run alz:check passes, and README, CHANGELOG, docs/target-facts.md and docs/spec-coverage.md match the command (the §9.6 Archive row covered)
- [ ] #5 A security review in a fresh context finds no blocker
- [x] #6 A run that writes holds a non-blocking lock on specs/ and opens every specs/ folder from it, refuses to rewrite a file with more than one link, another owner or a group the user is not in, keeps each rewritten file's mode and group, checks each file again just before its rename, and on a failed write restores every file it wrote that is unchanged since and reports each as restored or not (alz-io law tests, on Linux and macOS)
- [x] #7 The history read first tells a folder git does not take as a repository from a missing file (the error git, not SPEC302), sets an empty GIT_ALLOW_PROTOCOL and core.fsmonitor=false, ends git once its output passes 1 MiB, stops all history reads at a 300 second budget, and runs no program from the repository's config (tests against a real repository, one timing a blob over the limit)
- [x] #8 On Windows alz spec archive exits 69 before it reads anything, and the diff escapes control and format characters and backslashes (command tests)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Spec and decisions
LAYERING-SPEC §9.6 "Archive" (step 3's git call and its preflight, the lock, the writes, the undo of a failed write, the output after each kind of error, the exit codes and Windows), §9.6 "Limits", §4.3 (the exception, "Links", "Writing"), §4.5 (protected_paths do not limit archive), §6 "Git subprocesses" (GIT_NO_LAZY_FETCH from 2.45), §9.4 (the identity-call environment), §10 (the archive row), §10.1 (exit 69, the output classes) and §10.3 "alz diff". Decision-60, items 6, 7, 12, 13 and 14 most of all; docs/target-facts.md §22 holds the git and lock facts the code relies on. Builds on TASK-185.3.1, whose `archive` function and ArchivePlan this task wires.

### Shape
alz-io: SpecHistory, the History port over a new RepositoryCall::BlobAt with its preflight, and RepoRoot::archive, the locked write protocol with its undo, with new sys primitives (the folder lock, the folder move, the fstat of a file to rewrite). alz: the clock read once and turned into a UtcDay, `alz spec archive <id> [--dry-run]`, the escaped diff, the output and exit codes. Docs and the .layer/ invariant.

### The git read (§9.6 "Archive", decision-60 items 6, 12 and 13)
- Preflight, once, before the first read: `git rev-parse --git-dir` in the repository root with LC_ALL=C, as §9.4's call. A failure (not a repository, a `safe.directory` refusal) is HistoryFailure::NotARepository, the error git `cannot read the history of specs/: git does not take this folder as a repository`, never SPEC302.
- `RepositoryCall::BlobAt { root, commit, file }` runs `git -c core.fsmonitor=false cat-file blob --end-of-options <commit>:./specs/<context>/<spec.md|architecture.md>` in the repository root, as an argument array with no shell. The commit is a CommitId (40 or 64 lower-case hex, checked by SPEC132 or SPEC180); the path is a ContextName and a fixed name. `<rev>:<path>` is a tree lookup, not a pathspec. The `./` form reads the path from the working directory, so a repository that is a folder of a larger work tree is read at its own path (target-facts §22).
- Through the §6 git runner: the git found once on PATH, 2.30 or later, no terminal, the 2 minute deadline, the whole process group ended. The environment is repository_environment (§9.4) plus GIT_NO_REPLACE_OBJECTS=1, GIT_NO_LAZY_FETCH=1 and GIT_ALLOW_PROTOCOL set and empty. git from 2.45 honours GIT_NO_LAZY_FETCH; for 2.30 to 2.44 the empty GIT_ALLOW_PROTOCOL allows no transport, so the lazy fetch dies (SMOKE on 2.50.1 without the first variable, SOURCE at v2.30.0). The 2.30 floor stays. cat-file blob reads no index and runs no filter, textconv, hook or pager; `-c core.fsmonitor=false` also covers a git that would consult it.
- Standard output is read up to 1048576 bytes: RepositoryCall gets a limit per call (today a fixed 64 KiB), and when the output passes it the runner ends git's process group at once instead of reading on (security S1). More output, a non-zero exit or text that is not UTF-8 is AtCommit::Unavailable, so SPEC302. A git that cannot start or is too old is the error git of GitRunnerError::diagnostic; a timeout or I/O failure is the error git with `cannot read specs/<context>/<file> at <commit>: git did not finish within 120 seconds`; each exits 1, writes nothing and prints nothing on standard output. git's standard error is never printed.
- A budget of 300 seconds covers all the history calls of a run, the preflight included (note N-e): each call's deadline is the shorter of 120 seconds and what is left, and a run that uses it up is HistoryFailure::Budget, the error git `cannot read the history of specs/: git did not finish within 300 seconds`.
- The runner and the preflight are made only when the change has a MODIFIED or REMOVED block and steps 1 and 2 passed; TASK-185.3.1 asks at most 64 times. A `git cat-file --batch` reader that reads every pair through one process is a possible later optimisation, not part of this task.

### Write protocol (RepoRoot::archive, crates/alz-io/src/fs/repo_root/archive.rs)
`RepoRoot::archive(&self, lock: &SpecsLock, plan: &ArchivePlan)` takes the typed plan (LivingFile, KebabName, ArchiveName) and builds the paths `specs/<context>/<file>`, `specs/changes/<id>/` and `specs/archive/<name>/` itself, never from a SafeRelPath a caller passes (security S5).
0. The lock (security S4, notes N-a and N-b): before the first read, `SpecsLock::acquire` opens `specs/` with O_NOFOLLOW and O_DIRECTORY and takes `flock(LOCK_EX | LOCK_NB)` on that handle. EWOULDBLOCK is RepoError::Busy, the error spec at `specs/` `another alz spec archive is running`; any other failure is RepoError::Lock, `cannot lock specs/: <cause>`; either way nothing is read. A missing `specs/` takes no lock and is the usage error for no open change. Every other `specs/` folder the run reads or writes (`<context>/`, `changes/`, `archive/`) is opened from the locked handle, never by a path from the root again, and the SpecReader of the run reads through it too. The lock lives until after the folder move or the undo; --dry-run takes none. (flock on a folder handle: SMOKE on macOS, target-facts §22; law 7 runs on Linux CI too.)
1. Check, before any write, under the lock:
   - each FilePlan with `before`: opened without following a link, one fstat gives a regular file, st_nlink 1, st_uid equal to the effective uid, st_gid the effective gid or one of getgroups(), and the bytes read through that handle equal `before` (security S2, R1). Otherwise RepoError::Changed (`changed since it was read; run alz spec archive again`), RepoError::Linked (`has more than one link; archive rewrites only a file with one`), RepoError::Foreign (`belongs to another user; archive rewrites only files of the user who runs it`) or RepoError::ForeignGroup (`belongs to a group the user who runs it is not in; archive rewrites only files whose group it can keep`). The kept mode and gid are taken from that fstat;
   - each FilePlan without `before` has nothing at its path;
   - each file of the change folder holds the recorded bytes, and `specs/archive/<name>` is absent;
   - then open the `specs/changes/` handle, and open `specs/archive/` or create it (0777 less the umask), remembering whether this run created it: from here on the run has written, and a failure undoes (security S6, architecture note 6).
   Any failure before that writes nothing and exits 1 with nothing on standard output. --dry-run makes every check of this step except the lock and the opening or creating of `specs/archive/` (note N-d).
2. Only now is the diff printed (by the command). Files in path order:
   - an existing file: temporary file in its folder, written and synced; `fchown(temp, -1, old gid)` and then `fchmod` with FilePermissions::Kept (the old mode less set-id and sticky bits), so the group survives on Linux, where a new file takes the process's effective gid unless the folder is set-group-id (target-facts §22; R1). A failing fchown is a write failure and undoes; the ForeignGroup check makes it rare. Just before the rename the name is opened again and compared with what the check saw (device, inode, mode, gid and bytes), else Changed; then renamed over it. The owner is the running user; ACLs and extended attributes are not carried over, and a default ACL of the folder applies to the new file;
   - a new file: create_new (linked, never replacing) with a new FilePermissions::Umasked(0o644), 0644 less the umask (review N4), where build keeps its forced 0644.
3. The folder last: `move_child_folder_without_replacing(changes, id, archive, name)`, renameat_with NOREPLACE across the two handles, falling back to renameat (which replaces only an empty folder) where the flag is unsupported, as rename_child_without_replacing does. The Windows seam gets the same uninhabited stub as its siblings.
- Undo (security S6, note N-c): a failure after anything was written (the archive folder, a file, a re-check, the move) restores in reverse order. A rewritten file is written back from `before` through the same protocol, group included, only while the name still holds what archive wrote (device, inode and bytes of the written file); a created file is unlinked only while it is still the inode and bytes archive linked; a created `specs/archive/` is removed when empty. A file edited since archive wrote it is left alone and reported `could not be restored: changed since alz spec archive wrote it`. It reports the first error (`cannot be written: <cause>` at its path) and per written file `note [spec] <path>: restored` or `error [spec] <path>: could not be restored: <cause>; run git restore -- <path>` (`could not be removed: <cause>; delete it` for a created file); exit 1.
- The folder move is the commit point; before it the change is open. A killed run can leave merged files and the open change: a rerun refuses with SPEC112, SPEC131, SPEC182, SPEC184, SPEC301 or SPEC304, and `git restore` or `git mv` recovers (§9.6). A killed run can leave `.alz-<pid>-<n>.tmp`, which lint reports as SPEC102.
- --dry-run builds and prints the plan after its checks and never calls SpecsLock or RepoRoot::archive's write steps.

### Output and exit codes (§9.6 "Archive")
- Standard output on success and dry run: the §10.3 diff of each file in path order (a created file against empty text), each line's class 1 characters other than the line feed that ends it written `\u{XXXX}` and each `\` as `\\` (a new escaped mode of render::diff, review N3), `rename from specs/changes/<id>/`, `rename to specs/archive/<name>/`, then `spec archive: <id> archived to specs/archive/<name>/; <n> files changed`, or `spec archive: dry run; <id> would be archived to specs/archive/<name>/ and <n> files would change; nothing written` (file or files by count). The after-merge notes of other open changes go to standard error with the warnings.
- A refusal: the findings of the one step that found errors, on standard error in lint's format and order, then `spec archive: <id> refused with <e> findings; nothing written` on standard output (finding or findings), exit 1, no diff.
- Errors before any write (the error git, the lock, a failed check, a store the operating system refuses to read): the error on standard error, nothing on standard output, exit 1.
- A failed write: the diff and rename lines already printed, the error and the per-file notes on standard error, then `spec archive: <id> not archived; the change is still open`, exit 1.
- Usage errors exit 2 with nothing on standard output: an id that is not kebab-case, one that names no open change (lint's message), an unknown option. An internal failure exits 70.
- On Windows the command refuses before it reads anything: the error spec `alz spec archive is not available on Windows`, exit 69 (§10.1).

### Capabilities
- Read: the SpecReader of RepoRoot (no link followed, 1 MiB per file, 10000 entries), wrapped in Recorded.
- History: the GitRunner and the repository root path, for the preflight and BlobAt only, made only when needed.
- Clock: the binary reads the system clock once (crates/alz/clippy.toml allows it) and turns it into a UtcDay; alz-core and alz-io stay without it.
- Lock and write: SpecsLock and RepoRoot::archive only, below specs/ only. No other capability writes.

### Laws the tests state
1. Byte-identical at command level: two copies of a fixture repository archive to trees equal byte for byte, with equal standard output, for a fixed day (an injected day in tests, the clock in the binary).
2. After a successful archive, `alz spec lint` exits 0 unless another open change modifies or removes a block that this change removes (review S6, architecture note 2): then archive prints that change's SPEC131 as a note after the merge, and lint reports it in that change's folder. When this change only modifies a block another open change also changes, lint stays clean and the other change's archive refuses with SPEC301.
3. A refusal changes no file: each refusal and every --dry-run leaves the whole tree equal before and after (tree compare), a file changed before the write check included.
4. Idempotent or refuses: a second run after success is the usage error for no open change (exit 2) and changes nothing; a run after a simulated killed run (planned files written, folder left) refuses with SPEC112, SPEC131, SPEC182, SPEC184, SPEC301 or SPEC304 and changes nothing.
5. Write protocol, in alz-io with a real ScratchDir: a file changed after the plan gives Changed and nothing is written; a link at specs/archive or at a folder above a written path is refused and nothing is written through it; an archive folder that appears after the check is not replaced; a rewritten file keeps its permission bits (0600 stays 0600) and a created one is 0644 less the umask; a file with a second hard link is Linked and nothing is written; a file whose owner differs from the effective uid is Foreign and one whose group the user is not in is ForeignGroup (unit tests of the check on injected metadata, since a test cannot chown to another user without root); a 0640 file whose group is one of the user's groups other than the effective one keeps that group and mode after the rewrite (R1; the test picks a supplementary group from getgroups() and says so when the user has none); --dry-run reports Linked, Foreign and ForeignGroup the same way (note N-d).
6. Undo (security S6, note N-c): with a fault injected after the first file (the seam of the write step), every rewritten file is back to its bytes, mode and group, every created file is gone, a created specs/archive/ is removed, each gets its note, and the change stays open; with the file changed between the check and its rename, the re-check refuses and the undo runs; a fault after only specs/archive/ was created removes it; a written file edited before the undo reaches it is left as edited and reported as could not be restored.
7. The lock (security S4, notes N-a and N-b): while one process holds the lock, a second run is the error `another alz spec archive is running`, reads nothing and changes nothing; --dry-run runs beside it; a lock that fails otherwise (a `specs/` that is a link, say) is `cannot lock specs/: <cause>`; a missing `specs/` is the usage error; a context folder swapped after the lock is taken is not followed, because every folder is opened from the locked handle.
8. The git read, with a real repository in a ScratchDir (isolated HOME, GIT_CONFIG_NOSYSTEM): the blob at a commit is read; an unknown commit, a missing path, a tree path, a blob over 1 MiB and text that is not UTF-8 are Unavailable; a store in a subfolder of the work tree is read through ./specs/; GIT_DIR and GIT_INDEX_FILE in alz's environment do not redirect the call; a shallow clone and a partial clone without the blob are Unavailable and the blob is still missing afterwards (nothing fetched); the call's environment holds GIT_NO_LAZY_FETCH=1 and an empty GIT_ALLOW_PROTOCOL.
9. No program from the repository's config runs (review N2): a repository whose config sets core.hooksPath, core.pager, core.fsmonitor, a filter, a textconv and their attributes to scripts that write markers, read through BlobAt, leaves no marker.
10. Bounded output (security S1): a blob of 64 MiB is Unavailable, git's process group is ended once 1 MiB has passed, and the call returns well within the time reading the whole blob takes (the test states the bound it measures).
11. Outside a repository the preflight gives the error git and no block gets SPEC302; a fake git on PATH that sleeps makes the run stop with the budget error (the test passes a smaller budget through the seam that sets it, and states it).
12. Command tests (crates/alz/tests/spec_archive.rs, assert_cmd, a real git repository, Based on commits from git rev-parse): exit codes 0, 1 and 2 and which stream holds what after each kind of error; --dry-run; the usage errors; each catalogue example message of SPEC301 to SPEC307; a link rewritten in the diff; a control character and a bidi character in a block printed escaped; on Windows (cfg(windows) or a unit test of the dispatch) exit 69 before anything is read.

### Untrusted input and threat cases for the security review
Untrusted: every file of specs/, the repository's .git/config and the history git gives.
- T2 links inside specs/: reads through the no-follow reader (SPEC901); writes through RepoRoot with O_NOFOLLOW folders and renames of entries; a link planted between check and write fails the re-check or an open; a change folder swapped for a link just before the rename moves the link, not its target; paths built only from typed names (security S5), and every folder opened from the locked `specs/` handle (N-b).
- T3 size and cost: at most 64 history reads (SPEC306), each ended once its output passes 1 MiB, all within a 300 second budget.
- T4 git injection and configuration: no shell, hex after --end-of-options, grammar-checked names, §9.4's environment plus GIT_NO_REPLACE_OBJECTS, GIT_NO_LAZY_FETCH and an empty GIT_ALLOW_PROTOCOL, with GIT_DIR and its kin removed, `-c core.fsmonitor=false`, no hook, filter, textconv or pager (law 9), no git output printed; the preflight keeps a foreign or refused repository from reading as SPEC302.
- T5 TOCTOU: the lock serialises archives; one recorded read, the check, a re-check just before each rename, create by link, folder move with NOREPLACE, and the undo. A writer that ignores the advisory lock (an editor, git) can still race the last re-check; that needs a concurrent writer in the repository, outside the threat model. A folder swapped above the root can at worst change a conflict answer and never leads to a write.
- T6 terminal and agents: findings print ids, paths and line numbers; the diff escapes control and format characters and backslashes.
- T7 permissions and ownership: one link, the user's own files and groups only; kept permission bits and group from the same fstat, set with fchown before fchmod and checked again before the rename, so a group-shared file never moves to the process's group (R1); ACLs and extended attributes not kept, a default ACL of the folder applies; created files 0644 less the umask, a created folder 0777 less the umask.
- T8 protected paths: specs/** is protected from the build, not from archive, and protected_paths entries do not stop archive (§4.5 now says so and points to CODEOWNERS).
- T9 temporary names never collide with store names and show as SPEC102 when left over.
- T10 agents: an agent can run archive; the guard is the review of its diff in the pull request (§9.6 "Limits").

### Docs, layer and release
- docs/LAYERING-SPEC.md: the planned marks of §9.6 ("Archive", "The living architecture", the intro), §4.3, §4.5, the rule catalogue and §10.1's exit 69 sentence come off, and the §10 row moves to the table of built commands. docs/spec-coverage.md: the §9.6 Archive, The living architecture and Rule catalogue rows become covered with their tests, and the §4.3 and §4.5 entries leave "Known differences".
- README.md (the command list) and CHANGELOG.md [Unreleased], whose line says CI needs the full history (fetch-depth 0) and that a change may need at most 64 history reads.
- .layer/instructions/50-repo.md: replace "Never overwrite a file the tool did not generate." with "Never overwrite a file the tool did not generate, with one exception: `alz spec archive` rewrites `spec.md` and `architecture.md` files inside `specs/`, creates them for a context that has none, and moves change folders there; it refuses on any finding and prints the diff first (LAYERING-SPEC §4.3, §9.6 "Archive")." Then `mise run alz:build` (AGENTS.md and layer.lock change) and `mise run alz:check`.
- No layer format, generated file or lock changes for users: a minor release through TASK-185.12.

### Files
- crates/alz-io/src/git/{repository.rs (BlobAt, the preflight, the stdout limit per call), runner.rs (ending the group when the limit passes)} and SpecHistory.
- crates/alz-io/src/fs/repo_root.rs, repo_root/archive.rs (check, write, move, undo) and repo_root/specs_lock.rs.
- crates/alz-io/src/sys.rs, sys/unix/change.rs, sys/unix/lock.rs, sys/windows/*.rs and sys/permissions.rs (move_child_folder_without_replacing, flock of a folder handle, the fstat facts, FilePermissions::Kept and ::Umasked).
- crates/alz-core/src/render/diff.rs (the escaped mode).
- crates/alz/src/cli.rs (SpecCommand::Archive, SpecArchiveArgs through parse_change, --dry-run), crates/alz/src/command/spec.rs, command/spec/archive.rs and the dispatch.
- crates/alz/tests/spec_archive.rs and fixtures/spec-archive/**, copied before use and never edited in place.
- docs/LAYERING-SPEC.md, docs/spec-coverage.md, CHANGELOG.md, README.md, .layer/instructions/50-repo.md, AGENTS.md and layer.lock (regenerated).

### Checks
mise run rust:check, the spec_coverage and diagnostic_codes tests, mise run alz:check, then a code review and a security review in fresh contexts. Laws 5 to 11 run on the Linux CI runners as well as on macOS (architecture note 9), and the first Linux run records the folder lock and the file-group facts in target-facts §22 as SMOKE. Criteria: #1 laws 1, 3 and 12; #2 laws 8, 10 and 11; #3 laws 3, 4, 6 and 12; #4 the docs and the alz:check run; #5 the security review; #6 laws 5, 6 and 7; #7 laws 8 to 11; #8 law 12 (Windows).
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented on branch feat/archive-command-185-3-2, stacked on TASK-185.3.1.

Commits: history read (9fe4a6b), locked write protocol (ec493e1), command (9cc77a9), command tests (0a6be90), .layer/ invariant and alz:build (f1fb2fd), docs (2c35600).

Shape: alz-core got history_environment and Finding::into_note / into_warning. alz-io got SpecHistory over RepositoryCall::BlobAt (1 MiB limit, process group ended on overflow, 300 s budget), the sys seam (lock_folder_exclusive, file_facts, set_file_group, move_child_folder_without_replacing, FilePermissions::Kept and Umasked, Windows stubs), and RepoRoot::open_specs -> SpecsFolder (dry-run check) / LockedSpecs (prepare) -> Prepared (write, write_with, abandon) with ArchiveError, WriteFailure and the WriteFaults test seam. alz got the command (lazy git: an add-only change starts no git), the clock read once, exit 69 on Windows.

Checks run: mise run rust:check twice (second run exit 0, 100 test binaries ok), mise run rust:ci exit 0, mise run alz:check passed, spec_coverage and diagnostic_codes tests ok, cargo clippy -D warnings for the Windows (x86_64-pc-windows-msvc) and musl (aarch64-unknown-linux-musl) targets clean. Linux was not run: the flock contention, the group and the NOREPLACE move laws ran on macOS only (target-facts section 22 marks them Linux UNVERIFIED until CI).

Choices the spec left open: (1) a context folder that vanished after the checks is created by the write and removed by the undo when empty; the spec now says so (section 9.6 Archive). (2) A created file that the undo removes is reported as note restored, as the spec words it. (3) The command reads the clock once; a clock before 1970 is the error spec cannot read the clock, exit 1. (4) A git the runner refuses is reported with its own section 6 diagnostic, not the generic history message. Found while testing: a file whose group the user is not in (for example /tmp on macOS, group wheel) is refused, as the spec says; test scratch folders use the user's own group.

Left for the security review (criterion 5): not done here.
<!-- SECTION:NOTES:END -->
