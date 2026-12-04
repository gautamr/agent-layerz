---
id: TASK-175.8
title: >-
  alz-io: Windows primitives for writes (write, create, adopt, clear, temp file
  and rename)
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-04T13:20:00Z'
labels:
  - area:rust
  - area:windows
  - area:security
milestone: m-9
dependencies:
  - TASK-175.7
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 317390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. Rename on Windows fails with a sharing violation while another process holds the target.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 RepoRoot write, create, adopt and clear work on Windows below a held handle chain
- [ ] #2 Replace-by-rename retries a sharing violation a bounded number of times, then fails with a clear error
- [ ] #3 The write tests pass on Windows
<!-- AC:END -->
