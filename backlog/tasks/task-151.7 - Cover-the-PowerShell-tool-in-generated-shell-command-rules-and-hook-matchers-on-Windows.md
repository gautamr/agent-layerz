---
id: TASK-151.7
title: >-
  Cover the PowerShell tool in generated shell-command rules and hook matchers
  on Windows
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T09:49:00Z'
labels:
  - area:spec
  - area:windows
  - discovered
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: medium
ordinal: 259390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On native Windows the PowerShell tool is the primary shell whenever it is on: always without Git Bash, and by default with Git Bash for claude.ai and Console accounts (docs/target-facts.md section 18, W3). Generated permissions name shell commands only as Bash(...) rules, for example Bash(cargo publish*) and Bash(git push --force*). With Git Bash, any Bash deny rule silently turns the PowerShell tool off for the session; without Git Bash there is no Bash tool and Bash rules do not restrict PowerShell commands. Hook matchers that name only Bash never fire for PowerShell calls. Decide whether the adapter mirrors each Bash(...) rule as PowerShell(...) and each Bash matcher as Bash|PowerShell, whether the layer format names the shell tool once, or whether the pilot turns the PowerShell tool off. Security only gets stricter down the stack. A change to generated output is user-facing and needs a version bump.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The spec says how a layer's shell-command permission rules and hook matchers apply to the PowerShell tool on Windows
- [ ] #2 An adapter test shows the rendered settings.json for a layer with a shell deny rule and a Bash hook matcher follows the spec
- [ ] #3 docs/target-facts.md has a SMOKE row for what a Bash deny rule does to the PowerShell tool on Windows, or this task records why DOCS suffices
<!-- AC:END -->
