---
id: TASK-180.5
title: alz check runs the docs check; README and CHANGELOG
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-21T14:14:00Z'
labels:
  - area:rust
  - area:cli
  - area:docs
milestone: m-6
dependencies:
  - TASK-180.3
  - TASK-180.4
parent_task_id: TASK-180
priority: high
type: feature
ordinal: 335390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The handoff asks for the docs check to run inside alz check as well as on its own, so CI that already runs alz check enforces the rules without a new step.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz check runs the docs check when the stack declares a docs section and reports its findings with its other checks; without a docs section alz check behaves as before (test names)
- [ ] #2 alz check --lock-only treats the docs check as the spec says (test name)
- [ ] #3 README documents the docs section and alz check docs with a hub example and a repo example; CHANGELOG Unreleased has a line per rule (diff)
- [ ] #4 This repository declares its docs role and mise run alz:check passes (command output)
<!-- AC:END -->
