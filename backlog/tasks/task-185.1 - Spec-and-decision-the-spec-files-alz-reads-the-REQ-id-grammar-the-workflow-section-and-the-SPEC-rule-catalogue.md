---
id: TASK-185.1
title: >-
  Spec and decision: the spec files alz reads, the REQ id grammar, the workflow
  section and the SPEC rule catalogue
status: In Progress
assignee:
  - '@architect'
created_date: '2026-12-25T15:15:00Z'
updated_date: '2026-12-26T04:31:00Z'
labels:
  - area:spec
  - needs:owner-approval
dependencies: []
parent_task_id: TASK-185
priority: high
type: task
ordinal: 341390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Code, the personal-layer skills and the hub pilot all cite the same formats and rule ids, so docs/LAYERING-SPEC.md fixes them first. The formats are defined by the personal-layer gr-spec skill (PL-26) and settled by the phase-1 pilot, so this spec follows that pilot instead of inventing formats. Specs, intake files and board files are untrusted repository content. The workflow section overlaps the review section of TASK-56.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 LAYERING-SPEC states the files alz reads (intake files from any source, capability specs, change folders with their deltas, hidden scenario folders), where they live in a hub, and which agents may read hidden scenarios, matching the gr-spec formats after the pilot
- [ ] #2 The REQ-<CONTEXT>-<nnn> id grammar, the accepted EARS forms, the NEEDS CLARIFICATION marker and the delta grammar are specified so matching is linear and no regular expression is built from repository text
- [ ] #3 A rule catalogue gives each rule a stable id, its roles and an example finding: lint, trace, archive and contract rules in separate id ranges, never reused
- [ ] #4 The workflow section is specified: phases, gates, the agent per phase, owner gates, coverage thresholds per gate, which layers may set it, and how a lower layer may change a gate only by an explicit override; its relation to the review section of TASK-56 is settled
- [ ] #5 The owner approves the spec section, and decision-57 records the context, decision and consequences
<!-- AC:END -->
