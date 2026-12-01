---
id: TASK-153.9.3
title: >-
  alz memory migrate: person-only dry run and --apply <plan>, backup and the
  narrow invariant exception
status: Done
assignee: []
created_date: '2026-12-01T04:59:00Z'
updated_date: '2026-12-01T15:47:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9
ordinal: 292390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-51 (b), (c): reader and writer capabilities, the person check, dry run then apply by digest, backup inside the store, secret scan per note, command tests; spec §9.1 exception and the AGENTS.md invariant; CHANGELOG. TASK-153.9 plan, step 3.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The dry run lists every note it would copy, merge or skip; apply loses no note, overwrites nothing and keeps a backup; a second run writes nothing; command tests prove each
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01 implementer (from the TASK-153.9.1 review): the 200-line MEMORY.md warning ('MEMORY.md has <n> lines; Claude loads the first 200', spec 7.14 The plan) belongs to this task: the core only returns the merged bytes (MergedIndex::bytes), so the command counts the lines and prints the warning. The core also compares note names after NFC and lower-casing (FoldedName, pub(super) in alz-core memory::migrate), treats every case variant of MEMORY.md as the index, and leaves the writer's exclusive create as the last guard against a name the fold misses.

2026-12-01 implementer, constraints from the security review of TASK-153.9.2 (no code yet):
- N1 (key trust): before trusting a linked worktree's key, bind it with git's back-pointer: <gitdir>/gitdir must equal <root>/.git (TASK-153.9.2 reads only the text of root/.git and opens nothing at the path it names, so it cannot do this; the migrate command, which reads, must). Treat CLAUDE_CODE_PROJECT_DIR_NAME like the XDG_* rule while __MISE_DIFF or DIRENV_DIFF is set (a moved key must not silently redirect the read). The dry run prints the key and each source folder it will read.
- N2 (sources): the memory folder's real path must lie in an account folder; put this check in one shared helper that detection and migrate both use (TASK-153.9.2 detection lists names under a linked projects/ without it). account_names.rs is_blocked checks the name only, so a ~/.claude-x that links to a blocked folder passes as an account. Decision: fix it in account_names.rs in TASK-153.9.3, by comparing real paths, because migrate is the first reader of contents there; no separate task filed.

2026-12-01 implementer, built on feat/memory-migrate-command.
Built: alz memory migrate [--apply <plan>] (crates/alz/src/command/memory/migrate.rs). Person check first via PersonAtTerminal (person_refusal in alz-core, shared with account allow), then gather/root/manifest, stack from the layer cache only (CachedLayers::memory_clients, new core memory_clients, a miss says run alz build), key (alz-io memory_key.rs: N1 back-pointer <gitdir>/gitdir must name root/.git; CLAUDE_CODE_PROJECT_DIR_NAME under __MISE_DIFF/DIRENV_DIFF must equal the root key), sources (alz-io memory_sources.rs, needs &PersonAtTerminal; fs/memory_folder.rs opens the real path one component at a time with O_NOFOLLOW, notes with O_NOFOLLOW|O_NONBLOCK, fstat, <= 1 MiB), store (alz-io memory_store_dir.rs: MemoryStoreDir locate/read, StoreWriter: 0700 folders, .alz/lock O_EXCL, backup .alz/backup/<UTC>/ with MEMORY.md and ledger.txt before the first write, create_new 0600, index via temp file and rename; re-plans under the lock and requires the same digest).
N2: account_names.rs now has the one shared helper memory_folders (real path must lie in an account folder, dedupe by real path) used by detection and migrate; account folders whose real path is a blocked folder (or inside one) are no accounts (account_dirs).
Core additions: memory::migrate report.rs (plan_lines, ledger, backup_folder_name, 200-line warning), refusal.rs, MigrationPlan::has_secret_findings, Unread::Unreadable.
Gaps found: (1) a memory folder outside $HOME (CLAUDE_CONFIG_DIR elsewhere) cannot be a TildePath, so it is printed as skip folder ... and its notes move by hand; it is not part of the digest. (2) Detection (TASK-153.9.2) still trusts the .git pointer without the back-pointer; only migrate binds it. (3) decision-51 says nothing on a store index that is not a regular file or two index-named store files: both refuse. (4) Note names print escaped in double quotes (spec 10.1 class 2); spec 7.14 Output updated to match. (5) Errors of the command use code memory-migrate at error level; spec 10.1 table has a second row.
Spec 7.14 Moving existing memory and 9.1 exception flipped to built; spec-coverage rows covered; AGENTS.md invariant exception added in .layer/instructions/50-repo.md and rebuilt; README Project memory and CHANGELOG updated.
Checks: mise run rust:check passes (2698 tests passed, 0 failed, 2 ignored, 91 test binaries); mise run alz:check passes.

2026-12-01 implementer, after the security review (no blockers).
S1: AGENTS.md invariant (.layer/instructions/50-repo.md) now names the project store as the second outside write, through the store capability, which removes its own lock and temp file; 'without following a link at the last component' is replaced, here and in spec 9.1, by what the code does (links on the path only when the folder's real path lies in an account folder; the real path is opened with no link). S2: threat-model skill updated (account-folders row with the 9.1 exception and the key check opening the gitdir the .git names, as git does (N6); checklist 1 store writer; 4 secret-skip; 8 migrate asks no question, terminal check is its only gate, O8). Rebuilt with alz:build.
S3 and N7: a link named like an account that points to the blocked folder lists nothing (alz-io memory_names test and command test: no source: line); an account folder whose real path is HOME or above is dropped; a memory folder whose real path is within a blocked folder is not read.
N1: the index is re-opened (NOFOLLOW) just before the rename and compared with what was read under the lock (absent for a new index); a change stops the run with ApplyFailure::IndexChanged, notes written stay, temp file removed; spec 7.14 says to run with no Claude session open. N2: temp file unlinked only after this run's create_new succeeded. N3: StoreWriter exists right after the lock opens, so a failed pid write removes the lock. N4: keep-both target printed escaped. N5: ProjectKey::from_override rejects Cf format characters; key printed escaped. N9: command test with __MISE_DIFF and CLAUDE_CONFIG_DIR inside the repository refuses and creates no store. Gap 3: spec sentence that a non-regular store index refuses.
Checks: mise run rust:check passes (2705 passed, 0 failed, 2 ignored, 91 test binaries); mise run alz:check passes.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
alz memory migrate is built: person-only (terminal check before any file-system call, no --yes), dry run then --apply <12-hex plan>, re-planned under a store lock. Reads only regular *.md directly in this repository's key folder of each account folder, through a link-free real path that must lie in an account folder; writes only the project store through alz-io's store capability (O_EXCL, NOFOLLOW, 0700/0600), with a backup and ledger before the first write and the index replaced only if unchanged. Secret findings skip the note and exit 1. A security review found no blockers; its 3 SHOULD and 9 NOTE items are fixed or recorded in the threat model. rust:check: 2705 passed, 0 failed.
<!-- SECTION:FINAL_SUMMARY:END -->
