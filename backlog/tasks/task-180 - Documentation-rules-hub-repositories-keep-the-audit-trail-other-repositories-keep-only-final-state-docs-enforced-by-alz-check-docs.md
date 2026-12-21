---
id: TASK-180
title: >-
  Documentation rules: hub repositories keep the audit trail, other repositories
  keep only final-state docs, enforced by alz check docs
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-21T14:13:00Z'
updated_date: '2026-12-21T14:15:00Z'
labels:
  - area:spec
  - area:rust
  - area:cli
  - area:docs
milestone: m-6
dependencies: []
priority: high
type: feature
ordinal: 330390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner-approved handoff from a client-hub session (2026-12-21). The rule: a hub repository holds the board (every Backlog.md file) and the full audit trail of its docs (history, moves, review evidence, reasoning). A non-hub repository holds only final-state docs; its audit trail is front matter only (dates created and last-reviewed, and an owner role or board handle). A doc may point to a decision or story by one ID but never narrates task history.

Today nothing stops history, evidence and raw sources from piling up in sibling repositories, and the first users (one client hub and five sibling repositories) want the tool to enforce the split. The hub session bumps its layer ref once the release is out.

The personal layer's documentation, distill-sources and trace-report skills (on the personal-layer board) cite the rule IDs this work fixes, so the rule catalogue in the spec comes first. Repository content is untrusted (AGENTS.md invariants): the check only reads, inside the repository root.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A fixture pair shaped like the first users (one hub, one sibling repository) passes alz check docs, and the same repository with a doc that narrates task history fails with path:line findings and rule IDs (test name)
- [ ] #2 TASK-180.1 to TASK-180.6 are done
<!-- AC:END -->
