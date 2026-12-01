---
id: TASK-153.9.2
title: >-
  Detect unmigrated Claude memory by names in alz build and alz doctor
  (memory-migrate warning)
status: To Do
assignee: []
created_date: '2026-12-01T04:59:00Z'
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
