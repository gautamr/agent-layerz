---
id: TASK-175.16
title: >-
  A clone of agent-layerz fails on Windows: five Backlog.md decision file names
  pass the 260-character path limit
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-04T13:47:00Z'
labels:
  - area:windows
  - discovered
milestone: m-9
dependencies: []
parent_task_id: TASK-175
priority: high
type: bug
ordinal: 325390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 2026-12-04 by the windows-2025 build job (TASK-175.1): actions/checkout failed with 'unable to create file ... Filename too long' for decision-11, 12 (archive), 30, 40 and 42. Backlog.md names a file after its title, so long titles make paths of 232 to 273 characters before the clone folder is added; Windows refuses paths over 260 unless core.longpaths and the LongPathsEnabled policy are both on. Anyone who clones this repository on Windows hits it. Decision titles may not be changed by hand (AGENTS.md), so the fix needs the CLI, a Backlog.md setting, or an owner exception. The build job works around it with a sparse checkout of crates and fixtures.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A plain git clone of agent-layerz into D:\a\agent-layerz\agent-layerz on windows-2025 succeeds without core.longpaths
- [ ] #2 A CI check fails when a tracked path is longer than a stated limit that leaves room for the clone folder
- [ ] #3 The windows-build job drops its sparse checkout
<!-- AC:END -->
