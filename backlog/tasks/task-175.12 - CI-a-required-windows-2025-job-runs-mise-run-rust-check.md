---
id: TASK-175.12
title: 'CI: a required windows-2025 job runs mise run rust:check'
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-04T13:21:00Z'
labels:
  - area:ci
  - area:windows
milestone: m-9
dependencies:
  - TASK-175.7
  - TASK-175.8
  - TASK-175.9
  - TASK-175.10
  - TASK-175.11
parent_task_id: TASK-175
priority: high
type: task
ordinal: 321390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 3 of decision-46. The mise binary is pinned by version and sha256 per platform in rust.yml.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 rust.yml has a windows-2025 job with the pinned mise Windows x64 hash that runs mise run rust:check
- [ ] #2 The job passes on main and is a required check
- [ ] #3 mise run workflows:lint passes
<!-- AC:END -->
