---
id: TASK-184
title: >-
  alz check docs: bound the cost of reopening folders from the root on deep
  trees
status: To Do
assignee: []
created_date: '2026-12-23T20:57:00Z'
labels:
  - area:rust
  - area:security
dependencies:
  - TASK-180.3
priority: low
ordinal: 340390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
alz check docs walks doc folders holding at most three folders open; when the walk goes back up to a folder it no longer holds, it reopens it from the root one segment at a time. A cloned repository with a folder near the path limit (about 2,000 levels on Linux) holding many subfolders that each hold one more folder makes each return cost a full reopen: about 2x10^8 openat calls for 100,000 subfolders, minutes of CPU, so a hostile pull request can stall a CI job until it times out. Time only: memory stays bounded and nothing outside the root is read. Found in the security review of TASK-180.3.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Reopening a folder costs at most a bounded number of openat calls independent of how often the walk returns to it (for example handles kept every sqrt(depth) levels of the current path), with O_NOFOLLOW and O_DIRECTORY on every open
- [ ] #2 A test with a folder at depth 1,000 or more holding thousands of subfolders that each hold a folder runs within a stated openat count or time (test name)
- [ ] #3 The spec 9.5 description of what the check holds open matches the code, and a security review finds no open issue
<!-- AC:END -->
