---
id: TASK-175.1
title: 'CI: cross-check the pure crates for x86_64-pc-windows-msvc on ubuntu'
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-04T13:20:00Z'
labels:
  - area:ci
  - area:windows
milestone: m-9
dependencies: []
parent_task_id: TASK-175
priority: high
type: task
ordinal: 310390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 1 of decision-46. alz-core, alz-adapter and alz-target-claude build for Windows today (TASK-23 notes, 2026-11-30); nothing stops a change from breaking that before the port lands.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 rust.yml has a job on a named ubuntu runner that adds the x86_64-pc-windows-msvc target in the job (as decision-42 does for other targets) and runs cargo check --locked --target x86_64-pc-windows-msvc -p alz-core -p alz-adapter -p alz-target-claude
- [ ] #2 The job passes on main and is listed in the required checks
- [ ] #3 mise run workflows:lint passes
<!-- AC:END -->
