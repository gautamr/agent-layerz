---
id: TASK-175.5
title: >-
  Spec: Windows cache and state locations, reparse points as links, the owner
  check and account allow on Windows
status: In Progress
assignee:
  - '@architect'
created_date: '2026-12-04T13:20:00Z'
updated_date: '2026-12-04T16:52:00Z'
labels:
  - area:spec
  - area:windows
  - area:security
milestone: m-9
dependencies:
  - TASK-175.4
parent_task_id: TASK-175
priority: high
type: task
ordinal: 314390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. Spec sections 4.3, 6, 7 and 7.13 are written for Unix (HOME, XDG, modes, uid).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The spec names the Windows cache and state folders and how their environment values are validated
- [ ] #2 The spec says every reparse point counts as a link, including OneDrive placeholders
- [ ] #3 The spec states the owner check on Windows and what alz account allow does there, per the spike's decision
<!-- AC:END -->
