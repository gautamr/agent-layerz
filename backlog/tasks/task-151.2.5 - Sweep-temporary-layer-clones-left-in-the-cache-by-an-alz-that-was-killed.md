---
id: TASK-151.2.5
title: Sweep temporary layer clones left in the cache by an alz that was killed
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-30T11:17:00Z'
labels:
  - area:io
milestone: m-9
dependencies: []
parent_task_id: TASK-151.2
priority: low
ordinal: 268390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the security review of TASK-151.2. A git: or github: layer is cloned into a .tmp- folder in the cache, which Drop removes on every error path. SIGINT or SIGKILL skips Drop, though, and leaves a full clone, including .git, behind. Nothing reads it and nothing ever removes it: it costs disk space and is not a security hole.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz removes .tmp- folders in the cache whose process no longer runs, without touching another live alz's folder
- [ ] #2 A test proves a stale folder is removed and a live one is kept
<!-- AC:END -->
