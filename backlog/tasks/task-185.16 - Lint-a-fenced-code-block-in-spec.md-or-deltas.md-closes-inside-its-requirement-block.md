---
id: TASK-185.16
title: >-
  Lint: a fenced code block in spec.md or deltas.md closes inside its
  requirement block
status: To Do
assignee: []
created_date: '2027-01-01T05:58:00Z'
updated_date: '2027-01-01T05:58:00Z'
labels:
  - area:spec
  - area:rust
  - discovered
dependencies:
  - TASK-185.2
parent_task_id: TASK-185
priority: medium
type: feature
ordinal: 358390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found while planning TASK-185.3 (decision-60): `spec.md` and `deltas.md` have no rule that a fenced code block closes, so a fence that opens in a requirement block and never closes hides every heading after it. Lint then sees fewer requirements than the file holds, and archive catches it only when a merged file reads back wrong (SPEC305). Decision-59 closed the same gap for `design.md` and `architecture.md` (SPEC171, SPEC180). This task gives the rule its id and wording in LAYERING-SPEC §9.6 first, then builds it.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 LAYERING-SPEC §9.6 and the rule catalogue state the rule under a new SPEC1xx id, with its role and an example message, before any code, and docs/spec-coverage.md has its row
- [ ] #2 A fenced code block that opens in a requirement block of spec.md or in a delta block of deltas.md and does not close inside that block is a finding at the line that opens it, and a fence that closes is none (tests built from the catalogue example)
- [ ] #3 The rule runs in alz spec lint and therefore in the first step of alz spec archive, and the diagnostic_codes and spec_coverage tests pass
<!-- AC:END -->
