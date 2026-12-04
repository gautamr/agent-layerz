---
id: TASK-175.17
title: >-
  Close the empty-folder junction gap on Windows with a vetted relative-open
  crate
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-04T15:17:00Z'
labels:
  - area:windows
  - area:security
  - area:rust
milestone: m-9
dependencies:
  - TASK-175.8
parent_task_id: TASK-175
priority: medium
type: feature
ordinal: 327390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-53 accepts, for phase 2, that another process with write access can turn an empty folder alz holds into a junction before alz creates its first entry, so a path-based write lands outside the repository (spike fact 1d). An NT open relative to the held handle refuses the swapped root (fact 1k), but that needs FFI, so it can only come from a crate (decision-27 keeps unsafe code inside dependencies). Owner: keep it as a follow-up.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A dependency decision picks a crate (cap-primitives on Windows only, or a smaller one) after reading its source: it opens relative to a held handle with the flags fact 1k used, and passes deny.toml
- [ ] #2 alz-io's Windows writes open each new entry relative to the held parent handle
- [ ] #3 A Windows test that swaps an empty held folder for a junction shows the write refused, and the spec's stated residual is removed
<!-- AC:END -->
