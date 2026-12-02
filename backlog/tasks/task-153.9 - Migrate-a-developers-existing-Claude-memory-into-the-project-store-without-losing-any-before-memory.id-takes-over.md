---
id: TASK-153.9
title: >-
  Migrate a developer's existing Claude memory into the project store, without
  losing any, before memory.id takes over
status: In Progress
assignee:
  - '@architect'
created_date: '2026-12-01T02:16:00Z'
updated_date: '2026-12-02T01:13:00Z'
labels:
  - area:spec
  - area:memory
milestone: m-10
dependencies: []
parent_task_id: TASK-153
priority: high
ordinal: 289390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Once a repository sets memory.id, Claude reads auto memory only from the project store (target-facts §19.1). The memory a developer already built up in each account folder is no longer loaded: $CLAUDE_CONFIG_DIR/projects/<key>/memory/, where <key> is the project path with / and . written as -. It is not deleted, just silently ignored, so an existing user who builds the new settings starts cold. Each account folder can hold its own copy for the same repository. New developers have nothing to migrate.

Owner's question, 2026-12-01: how does an existing developer move their memories? The design must cover:
(a) detection: alz doctor and alz build warn when an account folder holds memory files for this repository that the store lacks. Reading names only is already allowed by the account-folder invariant.
(b) a command, for example 'alz memory migrate', run by the person at a terminal like 'alz account allow'. It must have a dry run first; read the repository's key folder in every account folder, read-only; copy into the store; never overwrite; keep identical files once; merge the MEMORY.md indexes; report conflicts, with the source path recorded in each file's frontmatter; take a backup; and never delete the originals.
(c) the invariant change it needs. Reading account folder contents, and writing the store outside the repository, are both forbidden today (§9.1, AGENTS.md invariants), so this needs an owner decision.
(d) how it fits the memory provider contract (TASK-153.7, decision-47 (g)).
(e) the manual procedure to document until the command exists.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A decision records the migration design and the invariant change, and the owner accepts it
- [x] #2 alz doctor reports memory files in any account folder for this repository that the project store does not hold, reading names only
- [x] #3 The migrate command's dry run lists every file it would copy, merge or skip; the real run loses no file, overwrites nothing, keeps a backup, and a test proves each of these
- [x] #4 The README's Project memory section says to migrate before the first build with memory.id in a repository with existing memory
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Gate
decision-51 (proposed) holds the design and the invariant exception. Nothing below is built until the owner accepts it (AC #1); the task carries needs:owner-approval. On acceptance, create the four subtasks below (one reviewable PR each) and move this task's ACs onto them.

### Spec changes (drafted on this task's branch, uncommitted; they land with the implementation PRs)
- §7.14: new planned subsection **Migrating existing memory** (key, detection, who may run it, sources, plan, MEMORY.md merge, provenance, dry run then apply, backup, secrets, output, exit codes); the header note, the "alz never reads the store during a build" line, **Secrets** and **Extension points** amended (migration into the store root, not inbox/; migrate is the provider contract's first verb).
- §9.1: a planned name read (`projects/<key>/memory/` names, build and doctor) and the one planned content-read exception for `alz memory migrate`, writing only the store.
- §10: planned row `alz memory migrate [--apply <plan>]`.
- docs/spec-coverage.md: planned row for the new anchor (guard passes). docs/target-facts.md §19.1: three SMOKE rows on the key (main worktree root; every non-alphanumeric character as `-`; over 200 characters cut and hashed).
- Still to add in the implementation PRs: the `memory-migrate` warning row in §10.1's code table (needs its diagnostic_codes case in the same PR), the build and doctor lines in §10.3, and the AGENTS.md invariant text in `.layer/instructions/50-repo.md` (then `mise run alz:build`).
- User-facing: a new command, a new build and doctor warning, new files in the store. No layer format or generated-output change. Minor version (0.5.0 or the next minor) and a CHANGELOG entry.

### Types and states (gr-rust, doc-6, decision-22)
alz-core `memory::migrate` (pure, no I/O):
- `ProjectKey`: `of_root(&AbsolutePath) -> Result<ProjectKey, KeyProblem>` (each UTF-16 unit other than ASCII letters and digits becomes `-`), `from_override(&str)` for CLAUDE_CODE_PROJECT_DIR_NAME (one component, not `.` or `..`); `KeyProblem::TooLong { length }`.
- `NoteName` (ends in `.md`, no leading `.`, no `/`, no control character, at most 255 bytes) with `suffixed(&Sha256) -> NoteName` giving `<stem>.alz-<8 hex>.md`.
- `SourceFolder { shown: TildePath, real: AbsolutePath }`; `SourceEntry::{Note(SourceNote { name, bytes, sha256 }), Skipped { name, why: SkipReason }}`; `SkipReason::{Link, NotARegularFile, NotANoteName, TooLarge, SecretFinding(rule), FolderOutsideAccounts}`.
- `StoreSnapshot { files: BTreeMap<NoteName, StoreFile { bytes, recorded: Option<Sha256> }>, index: Option<Vec<u8>> }`.
- `MigrationPlan { entries: Vec<PlannedEntry>, index: IndexChange, digest: PlanDigest }`; `Action::{Copy, Same, KeepBoth, Skip}`; `IndexChange::{Unchanged, Create, Merge { added }}`; `PlanDigest` (12 lowercase hex, parsed from the `--apply` argument).
- Pure functions: `plan(&[SourceRead], &StoreSnapshot) -> MigrationPlan`, `with_provenance(bytes, shown, sha256)`, `merge_index(...)`, `unmigrated(account_names, store_names) -> usize` and the `memory-migrate` diagnostic.
- Command states: `Requested -> PersonChecked(PersonAtTerminal) -> Planned(MigrationPlan) -> Approved (digest equal) -> Applied(Report)`; a digest mismatch returns to `Planned` and stops.
alz-io (capabilities):
- `AccountMemoryNames`: lists names in each account folder's `projects/<key>/memory/` (build, doctor). Opens no file.
- `AccountMemoryReader::new(&PersonAtTerminal)`: the only code that opens a file in an account folder. Resolves the memory folder one component at a time, accepts a real path only inside an account folder (`account::folders`), dedups by real path, opens with O_NOFOLLOW and O_RDONLY, fstat regular, reads at most 1 MiB + 1.
- `MemoryStoreDir`: the store's one writer, like `StateDir`: real-path checks (not in a repository, account folder or git work tree), folders 0700, lock `<store>.alz/lock`, backup, `create_new` with 0600, MEMORY.md through a temporary file and rename. The clock is read only for the backup folder name.
- Store name listing beside `observe_memory_store`.
alz binary: `alz memory migrate [--apply <plan>]` in cli.rs (no other option; `--yes` is a usage error); build and doctor append the warning; check does not call it.

### Laws (proptest in alz-core)
1. Nothing lost: after apply, every source note is in the store (bytes or recorded hash equal) or the plan skips it with a reason.
2. No overwrite: every store file other than MEMORY.md is byte-identical after apply.
3. Idempotence: planning against the applied store gives no copy, keep-both or merge, and apply writes nothing.
4. Order independence: the plan does not depend on the order entries are listed within a folder.
5. Index: the old store index is a prefix of the new one; each source line is in the result; merging twice equals merging once; no blank line is doubled.
6. Provenance: the recorded hash of `with_provenance(b)` is sha256(b), and the body after the frontmatter is unchanged.
7. Key: only `[A-Za-z0-9-]`; up to 200 characters, the same length as the input in UTF-16 units; longer refuses.

### Command tests (crates/alz/tests/memory_migrate.rs and project_memory.rs; fake HOME, pty from alz-test-support)
Fixture: HOME with `.claude` and `.claude-work`, and `.claude-alt` whose `projects` links to `.claude/projects`; a repository whose path holds `.` and `_`, with `memory.id`; notes at the computed key.
- two_account_folders_each_contribute_their_notes
- a_linked_projects_folder_is_read_once
- a_name_clash_keeps_both_under_a_suffixed_name_and_reports_it
- an_identical_note_in_two_folders_is_copied_once
- memory_md_indexes_are_merged_without_duplicate_lines (the store's own index stays first)
- a_second_apply_changes_nothing (tree, bytes and mtimes equal; prints nothing to migrate; no new backup)
- the_dry_run_writes_nothing (HOME and repository byte-identical; store not created)
- inside_an_agent_session_it_refuses_before_any_file_system_call (each of the six markers, and without a terminal; exit 1; store absent)
- apply_with_a_stale_plan_refuses_and_changes_nothing
- the_originals_are_never_changed (bytes and mtimes of every account-folder file)
- a_link_in_the_memory_folder_is_skipped_and_never_followed (its target's marker never reaches the store)
- a_note_with_a_secret_is_skipped_by_rule_without_its_text_and_exits_1
- a_store_whose_real_path_is_in_the_repository_or_an_account_folder_is_refused
- a_key_over_200_characters_refuses_and_names_the_manual_procedure
- without_memory_id_it_refuses; a_usage_error_for_yes_exits_2
- the_backup_holds_the_old_index_and_a_ledger
- build_warns_memory_migrate_once_per_account_folder_with_missing_names; doctor_shows_it_and_it_is_not_a_problem; check_never_warns; after_migrate_the_warning_is_gone; build_and_doctor_open_no_note (notes with mode 000 still give the warning and no error)
- diagnostic_codes case for `memory-migrate`.

### Untrusted inputs
Note names and contents in account folders (written by agents that may have read hostile repository text): names validated and printed as §10.1 prints untrusted text, contents never printed, frontmatter never parsed as YAML (line-based insertion), 1 MiB cap, links never followed, folder real path must stay in an account folder. `CLAUDE_CODE_PROJECT_DIR_NAME` validated as one component. The `--apply` digest parsed as 12 lowercase hex. The store path comes from the validated `memory.id` and client segment, and its real path is checked before any write.

### Split (create on acceptance)
1. 153.9.1 core: key, note names, plan, provenance, index merge, digest, the laws. No I/O.
2. 153.9.2 detection: names-only listing in alz-io, the `memory-migrate` warning in build and doctor, its code row and case (AC #2).
3. 153.9.3 the command: reader and writer capabilities, person check, dry run and apply, backup, command tests; §9.1 exception and the AGENTS.md invariant; CHANGELOG (AC #3).
4. 153.9.4 docs (docs-writer, can start now): README Project memory section with the manual procedure, then the command once 153.9.3 ships (AC #4).

### Manual procedure (for the README, until 153.9.3 ships)
1. Before the first build or pull that sets `memory.id`, find the key: the main worktree's root path with every character other than a letter or digit written as `-` (`/Users/me/src/my.repo` gives `-Users-me-src-my-repo`). Windows keys: UNVERIFIED, check target-facts §20 before documenting.
2. In each account folder (`~/.claude`, each `~/.claude-*`, `CLAUDE_CONFIG_DIR`), look in `projects/<key>/memory/`.
3. The store is the path `alz ls` shows, or the one in AGENTS.md's Project memory line.
4. Copy each `.md` without overwriting (`cp -n`); a name already there with other content goes under a new name; add the missing lines of each `MEMORY.md` to the store's; keep the originals.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01 architect, batch 1 (worktree branch based on PR #85; claimed in the worktree, since the main checkout lacks the task and must not be edited).

Facts checked (SMOKE, Claude Code 2.1.326, env -i with a fake HOME and CLAUDE_CONFIG_DIR, no login, nothing under a real account folder; recorded in target-facts §19.1):
- The auto memory key is the main worktree's root path, for the root, a subfolder and a linked worktree alike (a linked worktree elsewhere got the main repository's key). Session transcripts still get a folder per working directory under projects/, so projects/ holds more keys than the memory key.
- Every character other than ASCII letters and digits becomes '-' (seen: '/', '.', '_', space, and 'é' as one '-'); case is kept. So the key is not one-to-one: /x/my.repo, /x/my-repo and /x/my/repo share one key, and so share Claude's memory.
- A key longer than 200 characters is cut to 200 and gets '-<hash>' (seen: '-3covco' for a 252-character path). alz does not reproduce the hash, so migrate refuses such a key and points to the manual procedure.

Draft recommendation (decision to follow, status proposed):
- Detection: alz doctor (and alz build, not alz check) compare names only: the names in <account>/projects/<key>/memory/ against the names in the store. Listing that folder is a new name-only read in §9.1; listing the store is a new read of the store's names.
- alz memory migrate: dry run by default; --apply <digest> applies only the plan the dry run printed (a required first step without a state file). Both refuse without a person at a terminal or inside an agent session, as alz account allow does; no --yes.
- Sources: doctor's account folders (CLAUDE_CONFIG_DIR, ~/.claude, ~/.claude-* except the blocked folders), deduplicated by the real path of each memory folder, so a linked projects/ counts once. Only regular files named *.md directly in the folder are read, opened without following a link.
- Copy: never overwrite; identical content kept once; a clash keeps both, the migrated copy as <stem>.alz-<8 hex of its sha256>.md; MEMORY.md merged by appending the source lines the store lacks; provenance as two frontmatter keys (source path and source sha256), so a rerun recognises its copies and changes nothing.
- Backup: the store's MEMORY.md and a ledger of added files, inside the store under .alz/backup/<UTC time>/, never in the repo; originals never edited or deleted.
- Secrets: the §9.2 built-in scan on every source note; a finding skips that note (reported by rule, never the text) and the run exits 1 after doing the rest.
- Provider contract: migrate is the first verb; alz keeps the account-folder read and hands the provider read sources; the built-in file provider applies the plan.

2026-12-01 architect, batch 2.
- decision-51 created (status proposed), body filled by hand (owner-approved exception), not committed.
- Spec draft on this branch, uncommitted: docs/LAYERING-SPEC.md §7.14 **Migrating existing memory** (new planned subsection) plus amended header note, store-read line, **Secrets** and **Extension points**; §9.1 planned name read and the one planned content-read exception; §10 planned row for alz memory migrate.
- docs/spec-coverage.md: planned row "§7.14 Migrating existing memory." and summary (§7 10 planned, all 229). `cargo test -p alz-test-support --test spec_coverage`: 9 passed, 0 failed.
- docs/target-facts.md §19.1: three SMOKE rows on the memory key, header date line updated.
- The `memory-migrate` code is named in prose only; its §10.1 table row waits for the PR that adds its diagnostic_codes case.
- Owner questions in a comment; needs:owner-approval set. Nothing committed or pushed.

2026-12-01 owner: accepted decision-51 with every recommendation of the nine questions (1 yes; 2 person only, dry run too; 3 build and doctor, never check; 4 store root; 5 skip the note, finish, exit 1; 6 backup inside the store; 7 provenance keys; 8 warning stays, ignore list only if noisy; 9 AC #4 reworded). decision-51 accepted; AC #1 checked.

2026-12-01: 153.9.1-153.9.4 done (PRs #90, #94, #95 and the alz memory migrate PR). Open: 153.9.5 (per-person mode, decision-52 proposed).

2026-12-02 release-engineer: release 0.5.0 prepared on branch chore/release-0.5.0 (owner approved 2026-12-02): crates/alz 0.5.0, alz-core and alz-io 0.4.0, alz-adapter 0.2.0 and alz-target-claude 0.3.0 unchanged. alz memory migrate, the memory-migrate warning (TASK-153.9.2) and the README migration section (TASK-153.9.4) ship in it. Filed here because no release task exists and this task's feature is the release's headline, as 0.4.0 used TASK-151. TASK-153.9.5 (per-person memory mode) is not built and is not in 0.5.0. Not tagged; the owner pushes v0.5.0 after merge.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-01T03:32:00Z

---

decision-51 (proposed) needs the owner. Blocked: every implementation subtask. Questions, each with the default the plan and spec draft use:
1. Accept the invariant exception as worded in decision-51 (c) and the §9.1 draft: alz memory migrate alone reads the *.md files directly in <account>/projects/<key>/memory/ for this repository's key, and writes only this repository's store? Recommend: yes.
2. May an agent run the dry run? (a) no, person only for both, as drafted (it reads note contents); (b) the dry run is open to agents, --apply needs a person. Recommend (a).
3. Detection in alz build as well as alz doctor (your (a)), or doctor only (AC #2)? Recommend both, never alz check, because the Stop hook runs check.
4. Migrated notes go into the store root, where Claude loads them, not inbox/ as decision-47 (g) said. Recommend the store root: it is already this person's memory of this project; inbox/ stays for the transcript digest.
5. A note with a secret finding: (a) skip that note, finish the rest, exit 1 (drafted); (b) stop the whole run, as §7.14 Secrets says today; (c) warn and copy. Recommend (a).
6. Backup inside the store under .alz/backup/<UTC time>/ (drafted, keeps the write exception to one folder) or in a sibling folder outside the store? Recommend inside.
7. Provenance as two frontmatter keys (alz_migrated_from, alz_source_sha256) changes each copied note's bytes; acceptable? Recommend yes: it makes reruns idempotent without a state file.
8. The warning stays while any account-folder note name is missing from the store, including notes skipped for secrets or left behind on purpose. Accept for now, with an ignore list only if it proves noisy? Recommend yes.
9. AC #4 says "migrate before setting memory.id", but the command reads memory.id to find the store. Suggest rewording to "migrate before the first build with memory.id". AC unchanged until you say so.

---
<!-- COMMENTS:END -->
