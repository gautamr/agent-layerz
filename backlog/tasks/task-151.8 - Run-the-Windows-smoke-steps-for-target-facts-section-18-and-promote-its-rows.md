---
id: TASK-151.8
title: Run the Windows smoke steps for target-facts section 20 and promote its rows
status: To Do
assignee: []
created_date: '2026-11-30T09:50:00Z'
updated_date: '2026-11-30T12:50:00Z'
labels:
  - area:windows
  - owner:human
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: high
ordinal: 260390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
TASK-151.1 recorded how Claude Code on native Windows runs hooks at DOCS and SOURCE (bundle) level only, because no Windows machine or runner was available. The steps S0 to S7 are in TASK-151.1's notes. A teammate on Windows runs the steps that need a login; a windows-latest GitHub runner can run the steps that only read the init event. A runner step that needs a model turn needs an API key secret, which has a running cost and is the owner's decision.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each row W1 to W11 of docs/target-facts.md section 18 is SMOKE, or says why it stays DOCS or SOURCE
- [ ] #2 Section 18 names the Claude Code, Windows and Git for Windows versions the smoke runs used
- [ ] #3 A result that contradicts a row updates the row and the affected follow-up tasks of TASK-151
- [ ] #4 The run records whether ~/ in autoMemoryDirectory expands to the user's home folder on native Windows (target-facts §19.1, decision-47)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30: the Windows rows were merged as target-facts §20 (W1 to W12), because §18 (line ends) and §19 (project memory) landed first.
<!-- SECTION:NOTES:END -->
