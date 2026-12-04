---
id: TASK-175.10
title: >-
  The git runner on Windows: no console window, no prompt, the process tree
  ended
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-04T13:21:00Z'
labels:
  - area:rust
  - area:windows
  - area:security
milestone: m-9
dependencies:
  - TASK-175.3
  - TASK-175.4
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 319390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. The Unix runner uses setsid, a process group and /dev/tty, none of which exist on Windows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 git runs with CREATE_NO_WINDOW, GIT_TERMINAL_PROMPT=0 and GCM_INTERACTIVE=never in its explicit environment
- [ ] #2 A timeout ends git and its children as the spike decided
- [ ] #3 The git runner tests pass on Windows
<!-- AC:END -->
