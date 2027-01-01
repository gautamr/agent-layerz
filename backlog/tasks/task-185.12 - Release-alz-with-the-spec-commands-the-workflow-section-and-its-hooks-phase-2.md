---
id: TASK-185.12
title: >-
  Release alz with the spec commands, the workflow section and its hooks (phase
  2)
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-25T15:17:00Z'
updated_date: '2027-01-01T06:33:00Z'
labels:
  - area:release
dependencies:
  - TASK-185.2
  - TASK-185.3
  - TASK-185.3.2
  - TASK-185.4
  - TASK-185.5
  - TASK-185.6
  - TASK-185.7
  - TASK-185.11
  - TASK-185.14
  - TASK-185.15
  - TASK-185.16
parent_task_id: TASK-185
priority: high
type: chore
ordinal: 352390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The client hub pilot moves from layer content to tool checks once a release carries them, and the personal layer pins that release. Releases are published only by CI from the owner tag.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A release carries alz spec lint with the design rules, archive and trace, the contract delta check, the workflow section with its eight gates, and the workflow hooks
- [ ] #2 The release notes say what each spec rule blocks, by rule id
- [ ] #3 The release version is recorded in this task and reported to the personal-layer board
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Release gate from the TASK-185.6 review: the personal layer must ship locked: [hidden_scenarios, gates.spec.owner, gates.plan.owner] before alz is released with the workflow section. Without those locks a repository layer can weaken the owner gates or set hidden_scenarios.main_session silently when no earlier layer set the key.

2026-12-31 (TASK-185.13, decision-59): the release gate grows. The personal layer ships workflow with gates.spec.checks [spec-review, domain-review] and gates.design.checks [architect-review, security-reviewer, domain-review], and locks [gates.spec.owner, gates.spec.checks, gates.design.owner, gates.design.checks, gates.plan.owner, hidden_scenarios], in the personal-layer release that pins this alz release; an older alz refuses gates.design, so the personal layer cannot set it earlier. The release note says that the generated Workflow section of AGENTS.md changes for every stack that sets workflow (eight gates, an edits line that names the design gate), and that a layer setting gates.design needs this release.
<!-- SECTION:NOTES:END -->
