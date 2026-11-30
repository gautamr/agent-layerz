---
id: TASK-153.2
title: 'Build local output: per-machine files alz writes but never commits (spec §4.6)'
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-30T12:14:00Z'
labels:
  - area:spec
  - area:io
milestone: m-10
dependencies: []
parent_task_id: TASK-153
priority: low
ordinal: 279390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Specified by decision-47 (a), built later, when a feature needs it (owner, 2026-11-30). Off by default, turned on per repository in the user config. Ownership goes in .git/agent-layerz/local.lock; a managed block in .git/info/exclude keeps the files out of git; .claude/settings.local.json stays protected.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Every requirement of spec §4.6 has a covering test, and the spec-coverage rows are covered
- [ ] #2 With local output off, every golden tree is byte-identical
<!-- AC:END -->
