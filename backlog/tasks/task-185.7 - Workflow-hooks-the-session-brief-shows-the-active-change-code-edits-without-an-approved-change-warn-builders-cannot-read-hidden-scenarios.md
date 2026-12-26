---
id: TASK-185.7
title: >-
  Workflow hooks: the session brief shows the active change, code edits without
  an approved change warn, builders cannot read hidden scenarios
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:17:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.6
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 347390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Instructions alone do not keep agents on the spec: they start without reading the active change, edit code for a task whose change was never approved, and pass tests by reading the acceptance scenarios they will be judged by. Hooks make these rules structural. Whether hook input names the agent reliably must be verified first (see TASK-39).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The session brief names the active change of the claimed task and the number of open NEEDS CLARIFICATION markers
- [ ] #2 An Edit or Write to code under a task whose change has no approved spec gate warns and names the gate; the warning does not block
- [ ] #3 Builder agents are denied every read of the hidden-scenario folders by Read, Grep, Glob and Bash, while QA and verify agents keep access; a hook test proves both
- [ ] #4 The target facts the hooks rely on are recorded in docs/target-facts.md, and a security review finds no blocker
<!-- AC:END -->
