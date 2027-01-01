---
id: TASK-185.5
title: A breaking contract change without a matching requirement delta fails CI
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
labels:
  - area:rust
  - area:cli
dependencies:
  - TASK-185.4
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 345390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Frontend and backend teams go back and forth when the contract changes under them. Contract first only holds if a breaking change to a published operation cannot land unless the spec says so through a MODIFIED or REMOVED delta of an open change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Comparing the OpenAPI bundle with the base ref, a breaking change to an operation whose x-req ids have no MODIFIED or REMOVED delta in an open change is a finding with a rule id and a non-zero exit
- [ ] #2 How breaking changes are detected (built in, or a pinned tool whose download is verified) is decided in the plan and recorded in the spec
- [ ] #3 Tests cover a breaking change with and without a delta, and a non-breaking change, with generic fixture contracts
<!-- AC:END -->
