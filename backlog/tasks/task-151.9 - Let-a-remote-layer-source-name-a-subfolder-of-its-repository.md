---
id: TASK-151.9
title: Let a remote layer source name a subfolder of its repository
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T10:17:00Z'
labels:
  - area:spec
  - area:sources
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: high
ordinal: 265390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A hub keeps its layer in a subfolder (hub/layer/, spec §2), but github: and git: sources name a whole repository; only path: can reach a subfolder, and path: needs a local clone. A team pilot's repositories and their CI need the team layer from a private hub repository by a remote source, pinned to a tag, so the layer must be addressable as a subfolder of a remote repository (for example a //sub/folder part). Found while designing the team pilot (TASK-151).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The spec defines a subfolder part for github: and git: sources, how it is validated (no .., no absolute path, no link leaving the repository), and how layer.lock records it
- [ ] #2 Command tests build and check a stack whose layer is a subfolder of a remote repository pinned to a tag
<!-- AC:END -->
