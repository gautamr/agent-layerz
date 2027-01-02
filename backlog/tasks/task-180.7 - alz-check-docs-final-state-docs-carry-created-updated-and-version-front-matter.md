---
id: TASK-180.7
title: >-
  alz check docs: final-state docs carry created, updated and version front
  matter
status: To Do
assignee: []
created_date: '2027-01-02T02:43:00Z'
labels:
  - area:spec
  - area:rust
  - area:docs
dependencies: []
parent_task_id: TASK-180
priority: high
type: feature
ordinal: 362390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner decision, 2027-01-02, in a client-hub session: every final-state doc in a repo-role repository carries created, updated and version in its front matter, as well as its owner role and last-reviewed date (the personal layer's PL-22 and PL-33 teach it). Spec first: add the rule, with a stable rule ID, to the docs rule catalogue (TASK-180.1's section of LAYERING-SPEC). Then check it in alz check docs with path:line findings. The living spec.md and architecture.md that archive writes count as final-state docs.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 LAYERING-SPEC's docs rule catalogue has the rule with a new stable ID, saying which files it covers and what counts as a valid date and version. spec-coverage.md rows and totals updated (spec_coverage test)
- [ ] #2 alz check docs reports a repo-role final doc missing created, updated or version, or holding a malformed one, at path:line with the rule ID (command test)
- [ ] #3 A hub-role repository is not held to the rule for its audit-trail folders (command test)
- [ ] #4 CHANGELOG line. rust:check and alz:check pass
<!-- AC:END -->
