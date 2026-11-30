---
id: TASK-151.2.3
title: 'Warn when a copied file that starts with #! holds a carriage return'
status: To Do
assignee: []
created_date: '2026-11-30T09:52:00Z'
labels:
  - area:spec
  - area:windows
  - needs:owner-approval
milestone: m-9
dependencies: []
parent_task_id: TASK-151.2
priority: high
type: feature
ordinal: 263390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Spec §4.3 'Line ends' (written in TASK-151.2): the warning line-ends at <layer>:<path>. With the .gitattributes block git no longer repairs a script saved with CR LF on Windows, so the build says so. Plan: TASK-151.2.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A hook script, a skill file and a passthrough file that start with #! and hold a carriage return each give the warning line-ends with the spec message, and are still copied byte for byte (command test)
- [ ] #2 The diagnostic_codes guard has a case for line-ends at level warning, and mise run rust:check passes
<!-- AC:END -->
