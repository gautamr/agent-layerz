---
id: TASK-169
title: >-
  Verify the tools that skill scripts install (squawk, vacuum, oasdiff) by
  sha256, not by release number alone
status: To Do
assignee: []
created_date: '2026-12-03T07:24:00Z'
labels:
  - area:personal-layer
  - area:security
dependencies: []
priority: medium
ordinal: 303390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up from TASK-167 (2026-12-03). The tools pinned in skill scripts (squawk, vacuum, oasdiff) are installed by release number with no checksum check, because the aqua backend's sigstore verification failed in a restricted network. A compromised or replaced release asset would run unverified.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each tool is verified before use: per-platform sha256 values in the skill, or a skill-local mise.toml with a committed mise.lock that holds the checksums
- [ ] #2 A mismatching checksum stops the script with a clear error and runs nothing
- [ ] #3 The skill says how to update a pinned version and its checksums
- [ ] #4 Existing tests pass
<!-- AC:END -->
