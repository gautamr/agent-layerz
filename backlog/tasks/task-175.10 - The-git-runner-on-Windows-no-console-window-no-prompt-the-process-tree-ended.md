---
id: TASK-175.10
title: >-
  The git runner on Windows: no console window, no prompt, the process tree
  ended
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-04T13:21:00Z'
updated_date: '2026-12-04T15:25:00Z'
labels:
  - area:rust
  - area:windows
  - area:security
milestone: m-9
dependencies:
  - TASK-175.3
  - TASK-175.4
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 319390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. The Unix runner uses setsid, a process group and /dev/tty, none of which exist on Windows.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 git runs with CREATE_NO_WINDOW, GIT_TERMINAL_PROMPT=0 and GCM_INTERACTIVE=never in its explicit environment
- [ ] #2 A timeout ends git and its children as the spike decided
- [ ] #3 The git runner tests pass on Windows
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04, from the TASK-175.3 security review, hazards that matter once spawning is ported: tool/environment.rs joins the child PATH with ':' instead of std::env::join_paths; tool/locate.rs rejects only '/' as a separator, so bin\claude would be looked up on PATH; tool/environment.rs and tool/provider.rs match variable names case-sensitively, but Windows names (Path) are case-insensitive, so a variable meant to be dropped could reach the child.
<!-- SECTION:NOTES:END -->
