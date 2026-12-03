---
id: TASK-172
title: >-
  review-bash-guard and lint-migration.sh let a database review read .sql paths
  outside the repository
status: To Do
assignee: []
created_date: '2026-12-03T16:05:00Z'
labels:
  - area:personal-layer
  - area:security
dependencies: []
priority: high
ordinal: 306390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Discovered in the TASK-168 security review (finding S2). review-bash-guard.sh checks lint-migration.sh arguments only for a leading dash and a .sql ending, so the database-review agent may lint any absolute .sql path, for example a dump outside the repository named by text in a migration. A committed folder link (db -> ../../somewhere) is still followed: TASK-168 refuses only a file that is itself a link. squawk prints the source lines of a file it cannot parse, so the content of such a file can reach the transcript and a posted review. The api-review branch of the same guard already requires the real path to be inside the project and refuses secret-like names; lint-migration should get the same.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 review-bash-guard.sh refuses a lint-migration.sh argument whose real path is outside the project root, or whose name looks like a secret, as it does for the gr-api-design scripts
- [ ] #2 lint-migration.sh refuses a file whose real path is outside the repository root when it can tell the root (CLAUDE_PROJECT_DIR or git), and says so
- [ ] #3 Tests cover a folder link that leads outside, an absolute path outside the root and a secret-like name; the hook change has a fresh-context security review
<!-- AC:END -->
