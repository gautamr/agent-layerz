---
id: TASK-156
title: >-
  Leak guard: claude.local from the CLAUDE.local.md file name is reported as a
  private host name
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-30T11:55:00Z'
labels:
  - area:leak-guard
dependencies: []
priority: medium
ordinal: 277390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Every build of a repository that stacks personal layer v0.6.1 warns 'contains what looks like a private host name' for the personal layer's .gitignore, hooks/scripts/hub-guard.sh and tests/hub-guard.test.sh. The match is 'claude.local', taken from the file name CLAUDE.local.md, which Claude Code itself defines.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The leak-host detector does not report CLAUDE.local.md or claude.local when it is part of that file name, with a test
- [ ] #2 A real .local host name is still reported, with a test
<!-- AC:END -->
