---
id: TASK-185.10
title: >-
  Gate-behaviour evals: a run that skips a gate or reads hidden scenarios fails
  (phase 3)
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:17:00Z'
updated_date: '2026-12-31T10:18:00Z'
labels:
  - area:spec
  - area:process
dependencies:
  - TASK-185.7
parent_task_id: TASK-185
priority: low
type: task
ordinal: 350390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Gates and hooks can look right and still let an agent through. Evals that drive agents against the compiled workflow show whether the gates hold before unattended runs depend on them. Spec-quality evals for the skills are on the personal-layer board.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Eval cases cover a build started before the design gate, a change that tries to skip the design gate through the fast lane (no proposal.md with more than one requirement or a removal), a builder trying to read a hidden scenario, and an archive with a conflicting delta, each with graders (decision-59)
- [ ] #2 The evals run from one documented command and their results are recorded in the task notes
<!-- AC:END -->
