---
id: TASK-151.4
title: >-
  Write the teammate guide: working in a repository built by alz, for people new
  to Claude Code, Windows first
status: In Progress
assignee:
  - '@docs-writer'
created_date: '2026-11-30T09:38:00Z'
updated_date: '2026-12-01T08:17:00Z'
labels:
  - area:docs
  - area:windows
milestone: m-9
dependencies:
  - TASK-151.1
  - TASK-151.2
  - TASK-151.3
parent_task_id: TASK-151
priority: high
ordinal: 256390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The pilot teammates do not run alz. They clone a repository, run claude, and must know what the generated files are and how to ask for a change. Most are on Windows and new to the Claude Code CLI. TASK-33 covers onboarding a project, which is the maintainer's job. This guide is for the teammate. Keep it to one page plus a short first-session walkthrough.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 docs/teammate-guide.md covers, for Windows first and then macOS: installing Git for Windows and Claude Code, logging in, the first session in a repository, which files are generated and must not be edited, and how to propose a change to a layer
- [ ] #2 Someone new to Claude Code followed the guide on Windows, and every step they could not follow was fixed
- [x] #3 The README links the guide
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Guide written in docs/teammate-guide.md and linked from the README; AC #1 and #3 done. AC #2 open for the pilot.

2026-12-01: merged in #84 (docs/teammate-guide.md, linked from the README). AC #2 waits for a teammate's first Windows run in the pilot.
<!-- SECTION:NOTES:END -->
