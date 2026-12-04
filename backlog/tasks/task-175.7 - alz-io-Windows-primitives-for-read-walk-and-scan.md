---
id: TASK-175.7
title: 'alz-io: Windows primitives for read, walk and scan'
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-04T13:20:00Z'
updated_date: '2026-12-04T15:25:00Z'
labels:
  - area:rust
  - area:windows
  - area:security
milestone: m-9
dependencies:
  - TASK-175.3
  - TASK-175.4
  - TASK-175.6
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 316390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46: the read side of the primitives seam, on safe std per the spike's decision.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 ReadOnlyDir, Dir and the scan work on Windows through the seam, refusing every reparse point
- [ ] #2 Windows-only tests cover a junction, a symlink and a held-chain race
- [ ] #3 No unsafe code in any alz crate
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04, from the TASK-175.3 security review: (1) plain std::fs path lookups outside alz-io's sys seam still run on Windows (read-only, then fail closed): account/listing.rs (read_dir of HOME), account_names.rs, resolve/folders.rs, memory_names.rs, memory_key.rs, account/files.rs (canonicalize), account/state_place.rs, memory_store.rs, memory_store_dir.rs. Route them through sys primitives here. (2) lib.rs has a crate-level cfg_attr(windows, expect(unreachable_code, unused_variables, unused_mut, dead_code)); as primitives become real, narrow it to the modules that still take an empty Handle, so dead Unix-only checks (for example an owner check) do not hide on Windows.
<!-- SECTION:NOTES:END -->
