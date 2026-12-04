---
id: TASK-175.14
title: A Scoop bucket that updates itself from verified releases
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-04T13:21:00Z'
labels:
  - area:release
  - area:windows
  - needs:owner
milestone: m-9
dependencies:
  - TASK-175.13
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 323390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 3 of decision-46 (owner answer Q2: yes to a bucket repository in the owner's account). It mirrors the Homebrew tap (decision-41): agent-layerz holds no credential to it. The owner creates the repository.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The owner has created the bucket repository
- [ ] #2 Its scheduled and manual workflow reads the latest release, runs gh attestation verify on each Windows zip against release.yml, checks SHA256SUMS, writes the manifest and commits with its own token
- [ ] #3 scoop bucket add and scoop install alz run alz --version on a Windows runner
<!-- AC:END -->
