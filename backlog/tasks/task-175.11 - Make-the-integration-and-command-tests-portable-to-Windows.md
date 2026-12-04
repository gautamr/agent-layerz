---
id: TASK-175.11
title: Make the integration and command tests portable to Windows
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-04T13:21:00Z'
updated_date: '2026-12-04T17:35:00Z'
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
- [x] #1 The integration and command tests compile and run on Windows; Unix-only tests are cfg-gated with a reason
- [x] #2 The pty-driven tests have a Windows twin or a documented skip, as the spike decided
- [x] #3 mise run rust:check still passes on macOS and Linux
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04: merged in #114 (implementer). The workspace tests compile for x86_64-pc-windows-msvc; Unix-only tests are cfg(unix) with a one-line reason; the pty-driven tests are a documented skip on Windows (rustix has no pty there; pty-run has a stub main exiting 125). macOS unchanged: 2781 passed, 0 failed, 2 ignored (coordinator re-ran). The windows-2025 job runs the tests (report only): first run 1920 passed, 560 failed; alz-core has no failures, all failures are in alz-io and the command tests, as expected while every Windows primitive refuses.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The test suite compiles and runs on Windows, and CI reports 'Windows tests: P passed, F failed' on every PR (first run: 1920 passed, 560 failed). That count is the progress meter for TASK-175.7 to 175.10.
<!-- SECTION:FINAL_SUMMARY:END -->
