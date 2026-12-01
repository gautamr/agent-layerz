---
id: TASK-153.9.3
title: >-
  alz memory migrate: person-only dry run and --apply <plan>, backup and the
  narrow invariant exception
status: To Do
assignee: []
created_date: '2026-12-01T04:59:00Z'
updated_date: '2026-12-01T05:41:00Z'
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
- [ ] #1 The dry run lists every note it would copy, merge or skip; apply loses no note, overwrites nothing and keeps a backup; a second run writes nothing; command tests prove each
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01 implementer (from the TASK-153.9.1 review): the 200-line MEMORY.md warning ('MEMORY.md has <n> lines; Claude loads the first 200', spec 7.14 The plan) belongs to this task: the core only returns the merged bytes (MergedIndex::bytes), so the command counts the lines and prints the warning. The core also compares note names after NFC and lower-casing (FoldedName, pub(super) in alz-core memory::migrate), treats every case variant of MEMORY.md as the index, and leaves the writer's exclusive create as the last guard against a name the fold misses.
<!-- SECTION:NOTES:END -->
