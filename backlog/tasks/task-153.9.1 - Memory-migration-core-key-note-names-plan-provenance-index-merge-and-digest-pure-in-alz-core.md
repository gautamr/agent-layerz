---
id: TASK-153.9.1
title: >-
  Memory migration core: key, note names, plan, provenance, index merge and
  digest, pure in alz-core
status: To Do
assignee: []
created_date: '2026-12-01T04:59:00Z'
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
