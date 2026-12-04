---
id: TASK-175.9
title: 'alz-io: Windows CacheDir and StateDir with the chosen owner check'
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
  - TASK-175.5
  - TASK-175.7
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 318390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. Without an owner check the cache root is refused, so no remote layer could be fetched on Windows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 CacheDir and StateDir use the Windows locations and the owner check the spec names
- [ ] #2 A github: layer is fetched and cached on Windows
- [ ] #3 allowed.yaml and accounts.yaml behave as the spec says on Windows
<!-- AC:END -->
