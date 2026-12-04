---
id: TASK-175.4
title: >-
  Spike on a Windows runner: held-handle walk, reparse points, rename, git
  without a console
status: In Progress
assignee:
  - '@architect'
created_date: '2026-12-04T13:20:00Z'
updated_date: '2026-12-04T15:17:00Z'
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
- [x] #2 Recorded: CREATE_NO_WINDOW with GIT_TERMINAL_PROMPT=0 and GCM_INTERACTIVE=never, and the HOME, USERPROFILE and LOCALAPPDATA values under PowerShell and Git Bash
- [x] #3 A decision records the walk (safe std, or cap-primitives for Windows only), the owner check, process-tree control and the account allow prompt on Windows
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04: spike run on windows-2025 in draft PR #109 (never merged), runs 47360594632 and 47362128021. Facts in docs/windows-spike.md. Main finding: safe std with held handles pins names and refuses reparse points, but an EMPTY held folder can be turned into a junction by another process, and path-based writes then follow it (fact 1d); a relative open closes it (1k) but needs FFI. No maintained safe crate does a handle-based owner and DACL check. git: GCM_INTERACTIVE=never stops the hang; Child::kill leaves the tree, taskkill /T ends it. Owner answers 2026-12-04: accept the residual gap for phase 2, with TASK-175.17 as the follow-up; trust the cache and state folders by location. Recorded as decision-53 (accepted). Not verified on a runner: a standard non-elevated user, OneDrive, Windows 10.

2026-12-04 correction: AC #1 is not met in full. Every part is verified on the runner except how OneDrive placeholders look, which a GitHub runner cannot show (no OneDrive). It needs a Windows machine with OneDrive Files On-Demand, for example during the pilot's Windows smoke run (TASK-151.8). The rest of the task, and decision-53, stand.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
decision-53 settles phase 2: the Windows walk uses safe std with held handles and fails closed on reparse points, with a stated residual race on empty folders (follow-up TASK-175.17); cache and state live under %LOCALAPPDATA%\agent-layerz and are trusted by location; git runs with GCM_INTERACTIVE=never and is ended with taskkill /T; alz account allow is refused on Windows. Next: TASK-175.5 writes this into the spec.
<!-- SECTION:FINAL_SUMMARY:END -->
