---
id: TASK-185.11
title: >-
  Guide: the spec-driven workflow for teammates, and the README rows for the
  spec commands
status: To Do
assignee:
  - '@docs-writer'
created_date: '2026-12-25T15:17:00Z'
updated_date: '2027-01-01T06:49:00Z'
labels:
  - area:docs
dependencies:
  - TASK-185.4
  - TASK-185.6
parent_task_id: TASK-185
priority: medium
type: docs
ordinal: 351390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Teammates new to agents need one page on how a feature moves from screens to release and which alz command checks each gate; the spec sections are the contract, not a guide.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The teammate guide has a section on the workflow, the gates, the owner approvals and the alz spec commands, with a worked example in generic terms
- [ ] #2 README lists alz spec lint, trace and archive with one line each
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-31 (TASK-185.13, decision-59): the guide covers eight gates, with the design gate (gate 3) between spec and contract; design.md and the living specs/<context>/architecture.md; the three design reviewers; and the fast lane's owner-approved not-applicable record for the design gate.

From the review of the archive spec (TASK-185.3, decision-60, 2027-01-01): LAYERING-SPEC §9.6 "Limits" now says the Based on check of alz spec archive sees only the history of the branch it runs on, and that the teammate guide asks for archive to run on a branch that is up to date with the default branch. The guide should also say that CI runs of archive need the full history (fetch-depth: 0), and that an agent can run archive, so the diff in the pull request is what the reviewer checks. Proposed for the owner: a criterion for this on this card.

Second review of the archive spec (2027-01-01): LAYERING-SPEC §9.6 "Limits" also says the pull request that archives a change merges only while it is up to date with the default branch, with alz spec archive run again after each rebase or merge from it (in GitHub, the branch protection rule that requires branches to be up to date before merging). The guide should say this too.
<!-- SECTION:NOTES:END -->
