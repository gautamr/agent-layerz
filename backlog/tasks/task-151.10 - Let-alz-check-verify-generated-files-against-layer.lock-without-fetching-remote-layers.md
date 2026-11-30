---
id: TASK-151.10
title: >-
  Let alz check verify generated files against layer.lock without fetching
  remote layers
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T10:17:00Z'
labels:
  - area:spec
  - area:ci
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: medium
ordinal: 266390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
alz check rebuilds from the layers, so CI must be able to fetch every remote layer, which for a private team layer means a credential in every repository's CI. A team pilot wants CI to prove that the committed output is unedited and matches the lock, without access to the private layer. Decide what such a check can and cannot prove (it cannot prove the lock matches the layers) and how it is named. Found while designing the team pilot (TASK-151).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The spec defines the check, what it proves and what it does not, and its exit codes
- [ ] #2 A command test runs it with no network and no layer cache and it passes on an unedited build and fails on an edited generated file
<!-- AC:END -->
