---
id: TASK-153.9.2
title: >-
  Detect unmigrated Claude memory by names in alz build and alz doctor
  (memory-migrate warning)
status: In Progress
assignee: []
created_date: '2026-12-01T04:59:00Z'
updated_date: '2026-12-01T14:26:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9
ordinal: 291390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-51 (a): a names-only listing of <account>/projects/<key>/memory/ in alz-io and of the store's names; warning memory-migrate in build and doctor, never check. TASK-153.9 plan, step 2.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz doctor and alz build warn memory-migrate when an account folder holds *.md names the project store lacks, reading names only, and alz check never does; a test proves each
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01 implementer. Built on feat/memory-migrate-detect (from main at c676e11).
- alz-core: Code::MemoryMigrate (memory-migrate, warning); memory/migrate/detect.rs: missing_from_store (counts distinct names the store lacks, using the plan's NFC+lowercase fold of NoteName) and the warning (1 note ... is / n notes ... are, folder stripped as untrusted).
- alz-io: memory_names.rs, unmigrated_memory(env, root, store) -> Vec<UnmigratedFolder>. Lists names only (read_dir; entry kind from the listing, so links, folders and pipes are not notes). Account folders are the ones doctor counts (shared existing_account_folders). Memory folders deduped by canonical path, first name wins. Key: CLAUDE_CODE_PROJECT_DIR_NAME when set, else the main worktree root; a linked worktree is found from its .git file and the commondir file (both in the repository, lstat first, 4 KiB cap). A key the core refuses gives nothing.
- alz: command/memory_migrate.rs, called by build (before the diagnostics are emitted) and doctor (merged into the build block); check never calls it.
- Spec: §7.14 gets bold-lead anchors 'Detecting unmigrated memory.' (built) and 'Moving existing memory.' (planned) so the coverage matrix can mark detection covered; §7.14 header and store lines, §9.1 name-read bullet (now built), §10.1 row, §10.3 build and doctor lines. spec-coverage.md: two new rows, summary 177/25/29/0/231.
- AGENTS.md invariant text unchanged: 'Account folders are read for names only' still holds, so no .layer change and no alz:build.
- Checks: mise run rust:check passes, 2654 tests passed, 0 failed, 2 ignored; fmt and clippy -D warnings clean.
Gaps found: (1) doctor shows no note for a key alz cannot name (task allows it; not built). (2) Claude's treatment of a main worktree root that is a symlink is unverified (target-facts 19.1 records only the main root); alz uses the working directory as the OS reports it. (3) Detection does not require the memory folder's real path to lie in an account folder, only the migrate command does (spec 7.14 Sources). (4) A submodule or bare main repository is treated as its own root. (5) Warning stays for MEMORY.md names: an account MEMORY.md with a store lacking one counts as 1 note.
<!-- SECTION:NOTES:END -->
