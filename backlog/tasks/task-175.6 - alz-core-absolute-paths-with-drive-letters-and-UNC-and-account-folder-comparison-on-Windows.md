---
id: TASK-175.6
title: >-
  alz-core: absolute paths with drive letters and UNC, and account-folder
  comparison on Windows
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-04T13:20:00Z'
labels:
  - area:rust
  - area:windows
milestone: m-9
dependencies:
  - TASK-175.5
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 315390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. AbsolutePath requires a leading '/' and HOME is the home folder today.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 AbsolutePath accepts drive-letter and UNC paths when built for Windows and strips a \\?\ prefix; Unix behaviour is unchanged
- [ ] #2 Account-folder comparison on Windows is case-insensitive
- [ ] #3 Property tests cover both, and mise run rust:check passes
<!-- AC:END -->
