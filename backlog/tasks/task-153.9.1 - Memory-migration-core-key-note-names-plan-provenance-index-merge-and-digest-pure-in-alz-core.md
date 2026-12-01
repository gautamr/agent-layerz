---
id: TASK-153.9.1
title: >-
  Memory migration core: key, note names, plan, provenance, index merge and
  digest, pure in alz-core
status: To Do
assignee: []
created_date: '2026-12-01T04:59:00Z'
updated_date: '2026-12-01T05:23:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9
ordinal: 290390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Pure planning for alz memory migrate (decision-51 (b), (d); TASK-153.9 plan, step 1). No I/O. Property laws 1-7 of the TASK-153.9 plan.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The pure planner meets laws 1-7 of the TASK-153.9 plan (nothing lost, no overwrite, idempotence, order independence, index merge, provenance, key), each proved by a test
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01 implementer. Built crates/alz-core/src/memory/migrate (commit 96cb1ac on feat/memory-migrate-core): ProjectKey (of_root, from_override, KeyProblem), NoteName (+suffixed), NoteDigest, TildePath, SourceNote/SourceEntry/FolderRead/SourceRead/Unread, StoreFile/StoreSnapshot, plan() -> MigrationPlan {entries, index: IndexChange, digest: PlanDigest}, with_provenance, recorded_hash, merge_index, keep_both_line. Laws 1-7 are proptests in migrate/tests.rs (law 3 and the recorded-hash match mutation-checked). Deviations and gaps in the plan: (1) with_provenance takes (bytes, from) and computes the digest itself, so a wrong digest cannot be passed. (2) A keep-both name that holds other content skips the note (SkipReason::NameTaken); the spec was silent. (3) suffixed() cuts a stem that would pass 255 bytes at a char boundary; spec silent. (4) A blank index line is only a separator before an added line; the spec text 'only when the result does not already end with one' would have let a trailing blank be added alone. Spec 7.14 updated for 2-4. (5) Non-BMP characters count two UTF-16 units in the key, as the plan says; target-facts 19.1 did not try them (UNVERIFIED). (6) Case-insensitive file systems (macOS default): 'Foo.md' and 'foo.md' are different names to the core, so the writer's create_new is what stops an overwrite; consider a case-fold clash rule in 153.9.3. (7) Secret scan runs on every source incl. MEMORY.md on a lossy UTF-8 view. Coverage row for 7.14 Migrating existing memory stays planned. rust:check green: workspace 2610 passed, 0 failed, 2 ignored (pre-existing); spec_coverage 9 passed.

2026-12-01 implementer, follow-up: with_provenance now drops an existing alz_migrated_from line (and its indented continuation lines) from the frontmatter before inserting the two keys, so the key is never doubled (item 11 of the first notes is closed). Example test and proptest added; spec 7.14 Provenance has the sentence. Also fixed a flaky key-law test (prop_assume on NUL could abort with too many rejects). rust:check green: workspace 2612 passed, 0 failed, 2 ignored.
<!-- SECTION:NOTES:END -->
