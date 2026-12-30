---
id: TASK-185.6
title: >-
  The workflow section: parse, validate, merge across the stack and render
  phases and gates into the layer output
status: In Progress
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
updated_date: '2026-12-30T13:53:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.1
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 346390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phases, gates, the agent per phase and the owner gates are written today only as prose in skills, so a client or repository cannot see or adjust them and nothing checks that a gate ran. A declared workflow section lets alz validate it, render it into the commands and skills that run it, and report it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz parses and validates the workflow section; each schema error names the field and never prints its value
- [ ] #2 The section merges across the stack, and a lower layer changes a gate only through an explicit override that alz lint reports
- [ ] #3 alz build renders the effective phases and gates into the output the personal-layer change commands read, deterministically
- [ ] #4 alz doctor shows the effective workflow and where each gate came from
<!-- AC:END -->
