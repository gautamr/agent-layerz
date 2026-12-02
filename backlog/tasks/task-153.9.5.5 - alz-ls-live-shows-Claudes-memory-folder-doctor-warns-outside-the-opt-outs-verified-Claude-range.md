---
id: TASK-153.9.5.5
title: >-
  alz ls --live shows Claude's memory folder; doctor warns outside the opt-out's
  verified Claude range
status: To Do
assignee: []
created_date: '2026-12-02T02:41:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9.5
ordinal: 300390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-52 (a) and (b) parts not in TASK-153.9.5.2's scope: alz ls --live prints memory_paths.auto as Claude reports it and warns when it differs from the mode alz decided; doctor warns when the installed Claude Code version is outside the range in which the empty autoMemoryDirectory opt-out was verified (target-facts §19.1: 2.1.326 only today).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz ls --live prints the memory folder Claude reports and warns when it differs from the decided mode; doctor warns when the Claude version is outside the opt-out's verified range; tests prove each
<!-- AC:END -->
