---
id: TASK-149
title: Add alz to the mise registry so mise use -g alz works
status: To Do
assignee: []
created_date: '2026-11-29T13:06:00Z'
labels:
  - area:release
  - needs:owner-approval
milestone: m-7
dependencies:
  - TASK-55.8.4
priority: low
type: task
ordinal: 250390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Today mise installs alz through its github backend: mise use -g github:gautamr/agent-layerz. The mise registry (mise.jdx.dev/registry.html) maps short names to a backend, so an entry would give mise use -g alz. It is a pull request to the mise project, an outward-facing change the owner approves first. Check the registry's contribution rules and whether alz is already taken there.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The owner approves opening the registry pull request (owner comment)
- [ ] #2 mise use -g alz installs the released alz, or the reason the registry declined is recorded (run or link in notes)
<!-- AC:END -->
