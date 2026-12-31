---
id: TASK-185.9
title: >-
  Hard block option: refuse code edits under a task with no approved change
  (phase 3)
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:17:00Z'
updated_date: '2026-12-31T10:18:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.7
parent_task_id: TASK-185
priority: medium
type: feature
ordinal: 349390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Unattended runs cannot rely on an agent noticing a warning. Once the warning of the workflow hooks has run on real work without false positives, a project can choose to block instead.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 When the workflow section sets the block option, an Edit or Write to code under a task whose change has not passed the design gate is refused with the gate named (decision-59)
- [ ] #2 A fast-lane change whose spec gate passed and whose design gate has a not-applicable record with the owner's approval is not blocked; a change that leaves out proposal.md without meeting SPEC136 is blocked like any other (decision-59)
- [ ] #3 Tests cover warn and block modes and the fast lane
<!-- AC:END -->
