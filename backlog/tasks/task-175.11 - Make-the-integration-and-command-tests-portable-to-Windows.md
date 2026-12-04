---
id: TASK-175.11
title: Make the integration and command tests portable to Windows
status: In Progress
assignee:
  - '@implementer'
created_date: '2026-12-04T13:21:00Z'
updated_date: '2026-12-04T16:52:00Z'
labels:
  - area:rust
  - area:windows
  - area:testing
milestone: m-9
dependencies:
  - TASK-175.3
  - TASK-175.4
parent_task_id: TASK-175
priority: high
type: task
ordinal: 320390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. 21 test files use Unix APIs; the pty driver is Unix-only.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The integration and command tests compile and run on Windows; Unix-only tests are cfg-gated with a reason
- [ ] #2 The pty-driven tests have a Windows twin or a documented skip, as the spike decided
- [ ] #3 mise run rust:check still passes on macOS and Linux
<!-- AC:END -->
