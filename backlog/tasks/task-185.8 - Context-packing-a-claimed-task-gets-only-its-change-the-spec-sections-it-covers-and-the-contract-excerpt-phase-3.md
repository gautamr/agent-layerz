---
id: TASK-185.8
title: >-
  Context packing: a claimed task gets only its change, the spec sections it
  covers and the contract excerpt (phase 3)
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:17:00Z'
updated_date: '2026-12-31T10:18:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.4
  - TASK-185.6
parent_task_id: TASK-185
priority: medium
type: feature
ordinal: 348390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Builders that read whole specs and whole contracts lose the relevant part in the noise (context rot) and drift from the requirement they serve. Giving the builder only what the task covers keeps it on the spec and saves tokens.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 When an agent claims a task, alz assembles one bounded brief: the change and its design.md, the spec requirements the task covers, the contract operations whose x-req names them, the elements of the living architecture whose Addresses lines name those requirements, and the elements of those contexts that have no Addresses line (decision-59)
- [ ] #2 The brief never contains a hidden scenario, and its size is reported against a budget
- [ ] #3 The same inputs give a byte-identical brief, and tests cover a task with no covered requirement
<!-- AC:END -->
