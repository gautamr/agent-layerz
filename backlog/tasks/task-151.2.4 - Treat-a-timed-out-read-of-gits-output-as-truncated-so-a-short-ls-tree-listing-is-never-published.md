---
id: TASK-151.2.4
title: >-
  Treat a timed-out read of git's output as truncated, so a short ls-tree
  listing is never published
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
ordinal: 267390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found by the security review of TASK-151.2. After git exits, alz reads the rest of stdout for at most PIPE_GRACE (500 ms) and returns what it has, with truncated false (crates/alz-io/src/git/spawn.rs, gather). cat-file --batch is protected by its answer count, but ls-tree -r -z is not: a cut at a NUL boundary gives a shorter listing, which is written, checked against itself and published without some files, possibly a layer's deny rules. A layer cannot trigger it; it needs a scheduler stall. It applies to pinned path: layers today and to git: layers since TASK-151.2.2.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 When git exits normally, alz waits for end of stream, or a timed-out read sets truncated and the call fails
- [ ] #2 A test with a stand-in git that writes slowly after exiting proves no shorter listing is published
<!-- AC:END -->
