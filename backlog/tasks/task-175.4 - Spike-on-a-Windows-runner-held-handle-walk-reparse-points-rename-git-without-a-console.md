---
id: TASK-175.4
title: >-
  Spike on a Windows runner: held-handle walk, reparse points, rename, git
  without a console
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-04T13:20:00Z'
labels:
  - area:windows
  - area:spec
  - area:security
milestone: m-9
dependencies:
  - TASK-175.3
parent_task_id: TASK-175
priority: high
type: spike
ordinal: 313390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46, time-boxed to 2 days. The native walk stays alz's own on safe std, which is unverified. Owner answers: no unsafe in alz (Q4 c is off the table); the owner check uses a vetted crate if one passes intake, else a spec rule.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Recorded with evidence from a windows-2025 run: a directory held without FILE_SHARE_DELETE cannot be renamed or deleted by another process; a junction opened with FILE_FLAG_OPEN_REPARSE_POINT is seen as a reparse point; a non-empty held directory cannot become a junction; how std::fs::rename behaves against a held or open target; how OneDrive placeholders look
- [ ] #2 Recorded: CREATE_NO_WINDOW with GIT_TERMINAL_PROMPT=0 and GCM_INTERACTIVE=never, and the HOME, USERPROFILE and LOCALAPPDATA values under PowerShell and Git Bash
- [ ] #3 A decision records the walk (safe std, or cap-primitives for Windows only), the owner check, process-tree control and the account allow prompt on Windows
<!-- AC:END -->
