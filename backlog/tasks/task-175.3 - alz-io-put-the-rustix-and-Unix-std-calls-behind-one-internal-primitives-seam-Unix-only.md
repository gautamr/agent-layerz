---
id: TASK-175.3
title: >-
  alz-io: put the rustix and Unix std calls behind one internal primitives seam,
  Unix only
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-04T13:20:00Z'
labels:
  - area:rust
  - area:windows
milestone: m-9
dependencies: []
parent_task_id: TASK-175
priority: high
type: task
ordinal: 312390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 1 of decision-46. 25 alz-io source files call rustix directly. A Windows implementation needs one place to plug in. Behaviour must not change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every rustix, std::os::unix and std::os::fd call in alz-io's non-test code sits in one internal module; capability types call only that module
- [ ] #2 doc-6 names the primitives and the capability that uses each
- [ ] #3 mise run rust:check passes with no test changed, and mise run alz:check shows byte-identical output
<!-- AC:END -->
