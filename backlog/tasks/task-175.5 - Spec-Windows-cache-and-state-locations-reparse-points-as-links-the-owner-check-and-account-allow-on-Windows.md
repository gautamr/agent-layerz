---
id: TASK-175.5
title: >-
  Spec: Windows cache and state locations, reparse points as links, the owner
  check and account allow on Windows
status: Done
assignee:
  - '@architect'
created_date: '2026-12-04T13:20:00Z'
updated_date: '2026-12-04T17:35:00Z'
labels:
  - area:spec
  - area:windows
  - area:security
milestone: m-9
dependencies:
  - TASK-175.4
parent_task_id: TASK-175
priority: high
type: task
ordinal: 314390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. Spec sections 4.3, 6, 7 and 7.13 are written for Unix (HOME, XDG, modes, uid).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The spec names the Windows cache and state folders and how their environment values are validated
- [x] #2 The spec says every reparse point counts as a link, including OneDrive placeholders
- [x] #3 The spec states the owner check on Windows and what alz account allow does there, per the spike's decision
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04: spec written and merged in #113 (architect). §6 Windows cache and git subprocesses, §4.3/§9.1 links on Windows and the stated residual (TASK-175.17), §7.13 Windows environment, account files and alz account allow, §10 exit code 69 (not available on this platform). All marked planned. accounts.yaml on Windows: %LOCALAPPDATA%\agent-layerz\config. spec_coverage 9/9 and diagnostic_codes 2/2 pass. The owner merged it with these defaults. Open for later tasks: executable bits and modes on Windows, the Windows home folder for the project store and memory migrate (TASK-175.6), links above the repository root.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
decision-53 is in the spec, marked planned: Windows locations under %LOCALAPPDATA%\agent-layerz, trust by location, reparse points as links with the stated residual, git with GCM_INTERACTIVE=never and taskkill /T, alz account allow refused with exit 69.
<!-- SECTION:FINAL_SUMMARY:END -->
