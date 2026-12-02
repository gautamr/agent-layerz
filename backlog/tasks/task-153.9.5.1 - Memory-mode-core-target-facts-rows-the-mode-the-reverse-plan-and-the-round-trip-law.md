---
id: TASK-153.9.5.1
title: >-
  Memory mode core: target-facts rows, the mode, the reverse plan and the
  round-trip law
status: To Do
assignee: []
created_date: '2026-12-02T01:06:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9.5
ordinal: 295390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-52 (a), (c), point 4. Record the empty autoMemoryDirectory fallback and the pinned-path fallback in target-facts §19.1 with the verified Claude version range. Pure core in alz-core: the memory mode from the settings files' values, the reverse migration plan (store to one account folder), and the widened 'same' rule: a note and the same note plus only alz's provenance keys count as one, in both directions, with a new law. No I/O.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The core decides the memory mode, plans a store-to-account migration, and treats a note that differs only by alz's provenance keys as the same in both directions; target-facts records the opt-out facts; laws and tests prove each
<!-- AC:END -->
