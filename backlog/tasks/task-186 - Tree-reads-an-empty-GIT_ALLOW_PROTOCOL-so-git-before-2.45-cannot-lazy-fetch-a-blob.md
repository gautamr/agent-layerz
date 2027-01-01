---
id: TASK-186
title: >-
  Tree reads: an empty GIT_ALLOW_PROTOCOL so git before 2.45 cannot lazy-fetch a
  blob
status: To Do
assignee: []
created_date: '2027-01-01T06:30:00Z'
labels:
  - area:rust
  - discovered
dependencies: []
priority: medium
type: enhancement
ordinal: 359390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while reviewing TASK-185.3 (decision-60, docs/target-facts.md §22): git honours GIT_NO_LAZY_FETCH only from 2.45, not 2.44 as spec §6 said, so on git 2.30 to 2.44 the tree reads of §6 (a pinned path: layer, a clone) can still fetch a missing blob from a partial clone's promisor remote. An empty GIT_ALLOW_PROTOCOL allows no transport for that fetch on every git alz accepts (SMOKE on 2.50.1, SOURCE at v2.30.0). Archive's history read already sets it (§9.6 "Archive"). Out of scope: the archive read itself.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Spec §6 "Git subprocesses" states that every call that reads a tree also sets an empty GIT_ALLOW_PROTOCOL, except the calls that fetch, and why, citing docs/target-facts.md §22
- [ ] #2 The tree-reading calls set it, and a test with a partial clone and GIT_NO_LAZY_FETCH unset shows the read fails without fetching the blob (alz-io test against a real repository)
<!-- AC:END -->
