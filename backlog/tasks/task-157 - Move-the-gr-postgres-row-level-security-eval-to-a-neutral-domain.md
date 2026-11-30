---
id: TASK-157
title: Move the gr-postgres row-level-security eval to a neutral domain
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T11:55:00Z'
labels:
  - area:personal-layer
  - area:evals
dependencies: []
priority: low
ordinal: 278390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Personal layer eval evals/gr-postgres/design-sharing-table-with-rls/prompt.md uses a specific consumer domain: pet vaccination records shared with a vet. Public evals should use plainly generic domains, so that no eval can be read as hinting at real product work.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The eval tests the same row-level-security design on a neutral domain in the next personal layer release
<!-- AC:END -->
