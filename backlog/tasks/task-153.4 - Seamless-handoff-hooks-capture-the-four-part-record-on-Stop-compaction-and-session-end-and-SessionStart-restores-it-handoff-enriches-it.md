---
id: TASK-153.4
title: >-
  Seamless handoff: hooks capture the four-part record on Stop, compaction and
  session end, and SessionStart restores it; /handoff enriches it
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-30T12:14:00Z'
labels:
  - area:spec
  - area:memory
  - area:hooks
milestone: m-10
dependencies:
  - TASK-151.6
parent_task_id: TASK-153
priority: high
ordinal: 281390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-47 (c). The hooks run without alz, jq or any other runtime, in bash and PowerShell (owner, 2026-11-30). They never lock and never deny. They read only their own input and the current session's transcript.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A session that ends without /handoff leaves latest.md with the four parts, and the next session's SessionStart output contains it
- [ ] #2 A hook that fails to start never blocks a session
- [ ] #3 The /handoff command writes the fuller record in the same format
<!-- AC:END -->
