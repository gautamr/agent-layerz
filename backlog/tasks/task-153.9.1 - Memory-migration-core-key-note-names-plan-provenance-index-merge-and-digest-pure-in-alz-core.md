---
id: TASK-153.9.1
title: >-
  Memory migration core: key, note names, plan, provenance, index merge and
  digest, pure in alz-core
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-01T04:59:00Z'
updated_date: '2026-12-01T08:38:00Z'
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
- [x] #1 The pure planner meets laws 1-7 of the TASK-153.9 plan (nothing lost, no overwrite, idempotence, order independence, index merge, provenance, key), each proved by a test
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01 implementer. Built crates/alz-core/src/memory/migrate (commit 96cb1ac on feat/memory-migrate-core): ProjectKey (of_root, from_override, KeyProblem), NoteName (+suffixed), NoteDigest, TildePath, SourceNote/SourceEntry/FolderRead/SourceRead/Unread, StoreFile/StoreSnapshot, plan() -> MigrationPlan {entries, index: IndexChange, digest: PlanDigest}, with_provenance, recorded_hash, merge_index, keep_both_line. Laws 1-7 are proptests in migrate/tests.rs (law 3 and the recorded-hash match mutation-checked). Deviations and gaps in the plan: (1) with_provenance takes (bytes, from) and computes the digest itself, so a wrong digest cannot be passed. (2) A keep-both name that holds other content skips the note (SkipReason::NameTaken); the spec was silent. (3) suffixed() cuts a stem that would pass 255 bytes at a char boundary; spec silent. (4) A blank index line is only a separator before an added line; the spec text 'only when the result does not already end with one' would have let a trailing blank be added alone. Spec 7.14 updated for 2-4. (5) Non-BMP characters count two UTF-16 units in the key, as the plan says; target-facts 19.1 did not try them (UNVERIFIED). (6) Case-insensitive file systems (macOS default): 'Foo.md' and 'foo.md' are different names to the core, so the writer's create_new is what stops an overwrite; consider a case-fold clash rule in 153.9.3. (7) Secret scan runs on every source incl. MEMORY.md on a lossy UTF-8 view. Coverage row for 7.14 Migrating existing memory stays planned. rust:check green: workspace 2610 passed, 0 failed, 2 ignored (pre-existing); spec_coverage 9 passed.

2026-12-01 implementer, follow-up: with_provenance now drops an existing alz_migrated_from line (and its indented continuation lines) from the frontmatter before inserting the two keys, so the key is never doubled (item 11 of the first notes is closed). Example test and proptest added; spec 7.14 Provenance has the sentence. Also fixed a flaky key-law test (prop_assume on NUL could abort with too many rejects). rust:check green: workspace 2612 passed, 0 failed, 2 ignored.

2026-12-01 implementer, review fixes (commit 1c66c47): (1) secret::scan_bytes added (decodes as the leak guard: UTF-16 after a BOM, no NUL, lossy UTF-8; leak_guard::text::decode is now pub(crate)); the planner and the test helper use it. (2) Names are compared as NFC then lower-case then NFC (decided: NFC yes, because APFS ignores the normalisation form); a case variant is a clash, two sources differing only in case never both Copy, every case variant of MEMORY.md is the index (is_index is fold-based, StoreSnapshot::new drops them from the files), the test Disk model is case-insensitive and counts overwrites. (3) ProjectKey::of_root uses the components (KeyProblem::NotNormal for . and ..). (4) Generators: case variants, store files named like keep-both copies, Shape-based law 6 (CRLF, BOM, open frontmatter, fences in bodies, stray keys). (5) UTF-8 BOM handled in provenance and index compare; a UTF-16 note is copied unchanged (new, not in the review: UTF-8 lines cannot be inserted into UTF-16). (6) A note is migrated only when recorded_hash is Some; an invalid alz_source_sha256 line is dropped like alz_migrated_from. (7) Spec 7.14 wording fixed (folder order matters; one dash per UTF-16 unit, non-BMP UNVERIFIED). (8) keep_both_line writes (<target>) with CommonMark escapes. (9) PlanDigest takes six bytes through an array pattern (total, no Option), not first_chunk; SecretFinding holds Findings (non-empty by type); the filter side effect in the generator is gone. Not done: the fold is not a full file-system fold (Unicode special cases), by design: the writer's create_new refuses what it misses. rust:check green: workspace 2624 passed, 0 failed, 2 ignored.

2026-12-01 implementer, second review round: (A) StoreSnapshot::new(files, Option<(NoteName, bytes)>) -> Result<_, SnapshotError {NotAnIndexName, IndexListedAsNote}>; IndexChange::Create/Merge carry IndexWrite {name, merged}; Merge keeps the store's index name (memory.md stays memory.md); the test Disk model holds the index under its real name and the generators give stores a memory.md/Memory.md index (via the disk generator, not disk_files). 153.9.3 must list the store folder, pick the one index-named file as the index, and refuse a folder with two (SnapshotError). (B) A UTF-16 source index is converted to UTF-8 (leak_guard::text::strict_utf16, new) before the merge, skipped as SkipReason::UndecodableIndex when malformed; a UTF-16 store index gives IndexChange::Refused(StoreIndexIsUtf16) when sources have lines, notes still copied; is_nothing_to_migrate ignores a refusal. (C) 7.14 and 4.3 say the two folds differ on purpose and must not be merged. rust:check green: workspace 2627 passed, 0 failed, 2 ignored.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The pure planner of alz memory migrate is in alz_core::memory::migrate (key, note names, plan, provenance, index merge, plan digest), merged in #90. Laws 1-7 are proptests; two review rounds fixed the secret-scan decoding, case-folded name clashes, key normalisation, BOM and UTF-16 handling and the index name. rust:check: 2627 passed, 0 failed.
<!-- SECTION:FINAL_SUMMARY:END -->
