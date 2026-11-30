---
id: TASK-160
title: >-
  Role agents stop at maxTurns before reporting: reserve turns for the report,
  or raise the limit for broad briefs
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T14:07:00Z'
labels:
  - area:personal-layer
  - area:agents
dependencies: []
priority: medium
ordinal: 287390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen twice on 2026-11-30. In a client hub session, architect-review stopped at 40 turns twice and architect at 60, each on a broad review or doc brief; each finished when resumed. In this repository's session, architect agents stopped at 60 turns five times and implementer agents at 80 turns twice, every time with no report delivered; each finished after a nudge to write up. A stop without a report loses the agent's findings until someone resumes it, and invites a re-run that repeats the work.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The role agents' instructions tell them to keep a margin of turns, write drafts early, and always deliver a report before the limit, even a partial one
- [ ] #2 maxTurns is reviewed per role for broad review and documentation briefs, with the reason recorded
- [ ] #3 Over a week of use, the stops without a report are counted before and after the change, and the count goes down
<!-- AC:END -->
