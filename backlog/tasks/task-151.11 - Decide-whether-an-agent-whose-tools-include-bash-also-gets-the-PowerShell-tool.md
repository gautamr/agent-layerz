---
id: TASK-151.11
title: Decide whether an agent whose tools include bash also gets the PowerShell tool
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T14:58:00Z'
labels:
  - area:spec
  - area:windows
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: medium
ordinal: 288390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up of decision-49 (TASK-151.7). Permission rules and hook matchers now mirror bash onto PowerShell, but an agent's neutral tools list is unchanged. On native Windows without Git Bash, an agent limited to [read, bash] may have no working shell, or may reach PowerShell another way. Owner, 2026-11-30: a separate task.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 target-facts records what a subagent with tools: Bash gets on native Windows with and without Git Bash
- [ ] #2 A decision says whether the Claude adapter adds PowerShell to an agent's tools when it lists bash, with the overlay narrowing rules kept
<!-- AC:END -->
