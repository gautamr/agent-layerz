---
id: TASK-153.6
title: Codex wiring for the project store and handoff, with the Codex adapter
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T12:14:00Z'
labels:
  - area:memory
  - area:codex
milestone: m-10
dependencies:
  - TASK-126
parent_task_id: TASK-153
priority: low
ordinal: 283390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-47 (g). Codex memories cannot move, so Codex gets the project context and the latest handoff through a SessionStart hook's output. Project hooks need a trusted project and per-hash hook trust, and commandWindows exists (target-facts §19.3, DOCS).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A Codex session in a built repository starts with the store's context and the latest handoff
<!-- AC:END -->
