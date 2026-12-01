---
id: TASK-153.9.4
title: 'README: migrating existing Claude memory before the first build with memory.id'
status: Done
assignee: []
created_date: '2026-12-01T04:59:00Z'
updated_date: '2026-12-01T15:47:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9
ordinal: 293390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-51 (e): the manual procedure now, the command once the build subtask ships. TASK-153.9 plan, step 4.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The README's Project memory section says to migrate before the first build with memory.id, with the manual procedure, and the command once it ships
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01 docs-writer: the manual procedure is in README.md, section Project memory ("Already have Claude memory for this repository? Migrate it first"), with a pointer in docs/teammate-guide.md. Done: why, finding the key, account folders, the store (shown by alz ls, checked on main), copy without overwriting, clashes, MEMORY.md merge, keep originals. AC #1 stays unchecked: the part "and the command once it ships" waits for TASK-153.9.3 (alz memory migrate). The README has one line saying it is coming. Windows key and PowerShell steps are marked UNVERIFIED.

2026-12-01: the README's Project memory section now describes alz memory migrate (TASK-153.9.3) and keeps the manual steps.
<!-- SECTION:NOTES:END -->
