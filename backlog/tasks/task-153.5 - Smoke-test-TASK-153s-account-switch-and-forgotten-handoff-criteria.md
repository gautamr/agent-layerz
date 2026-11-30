---
id: TASK-153.5
title: Smoke-test TASK-153's account-switch and forgotten-handoff criteria
status: To Do
assignee:
  - '@qa-engineer'
created_date: '2026-11-30T12:14:00Z'
labels:
  - area:memory
  - smoke
milestone: m-10
dependencies:
  - TASK-153.3
  - TASK-153.4
parent_task_id: TASK-153
priority: high
ordinal: 282390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Prove TASK-153 acceptance criteria #2 and #3 with two temporary account folders, following the method of target-facts §14. Never use real accounts.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The recorded smoke run shows the same memory and latest handoff after an account switch, and a handoff left without /handoff
<!-- AC:END -->
