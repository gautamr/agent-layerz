---
id: TASK-143
title: >-
  The allow prompt needs stdin and stderr on the same terminal and ignores input
  typed before it
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-28T17:19:00Z'
labels:
  - area:security
  - area:rust
milestone: m-7
dependencies: []
priority: high
type: task
ordinal: 244390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Hardening of the person-only confirmation prompt of alz account allow (crates/alz-io/src/terminal.rs, spec §7.13) before 0.2.0.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The prompt refuses when stderr is not a terminal or not the same terminal device as stdin (pty tests)
- [ ] #2 Input typed before the question appears is discarded and never confirms (pty test)
- [ ] #3 Spec §7.13 states both rules, approved by the owner in the pull request
<!-- AC:END -->
