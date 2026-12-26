---
id: TASK-185.12
title: >-
  Release alz with the spec commands, the workflow section and its hooks (phase
  2)
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-25T15:17:00Z'
labels:
  - area:release
dependencies:
  - TASK-185.2
  - TASK-185.3
  - TASK-185.4
  - TASK-185.5
  - TASK-185.6
  - TASK-185.7
  - TASK-185.11
parent_task_id: TASK-185
priority: high
type: chore
ordinal: 352390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The client hub pilot moves from layer content to tool checks once a release carries them, and the personal layer pins that release. Releases are published only by CI from the owner tag.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A release carries alz spec lint, archive and trace, the contract delta check, the workflow section and the workflow hooks
- [ ] #2 The release notes say what each spec rule blocks, by rule id
- [ ] #3 The release version is recorded in this task and reported to the personal-layer board
<!-- AC:END -->
