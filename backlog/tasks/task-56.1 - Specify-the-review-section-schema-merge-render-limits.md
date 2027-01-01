---
id: TASK-56.1
title: Specify the review section (schema, merge, render, limits)
status: To Do
assignee: []
created_date: '2026-11-22T13:49:00Z'
updated_date: '2026-12-28T15:19:00Z'
labels:
  - area:spec
  - area:process
milestone: m-3
dependencies: []
parent_task_id: TASK-56
priority: high
ordinal: 43390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Design before code. Specify the review key of the workflow section, LAYERING-SPEC §7.15 "Review" (decision-57, decision-58), marked planned with task IDs:
- Schema: unit (subtask | task | parent | milestone, with what each means on a Backlog.md board: a parent is a task that has subtasks; milestone means the last open task of a milestone); reviewers (agent name, when: always, or labels and touches conditions); blocks (done | commit), the field this task first called gate. Where it lives is settled by decision-58: workflow.review in a layer's layer.yaml.
- Merge: as §7.15 "Merging" and "Locks" say. The most specific layer wins for unit and blocks; reviewers combine across layers by agent name; a later layer may add reviewers or widen conditions freely; removing or narrowing a reviewer is an override with a reason; a reviewer locked by the key path review.reviewers.<agent> in workflow.locked cannot be removed or narrowed by a later layer at all (same floor as locked hooks and deny rules, §7.5, §7.6). State which changes of unit and blocks tighten.
- Default when no layer declares review: today's behaviour (unit: task, reviewer always, security-reviewer on the security conditions), so nothing changes for existing repositories.
- Rendering: the review part of the generated Workflow section in AGENTS.md (§7.15 "Rendering") and a slot filled in the next-task skill (§ slots); alz explain review shows each layer's contribution.
- Lint: unknown unit or blocks, a reviewer no layer defines as an agent, an empty when, a label condition not in the board's label families.
- Inside a change, the review of the unit parent belongs to the verify gate (§7.15 "Review"); outside a change it gates its unit.
- Limits: alz cannot force an agent to run a review; enforcement is optional (separate task).
- Record the design as a decision with its body filled (standing exception).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 LAYERING-SPEC §7.15 "Review" specifies the review key of the workflow section: schema, default, merge with overrides and the locked floor, rendering, lint and limits, all marked planned with task IDs
- [ ] #2 A decision records the design and the chosen file location, with its body filled
- [ ] #3 The spec states how each unit maps onto Backlog.md structure (parent and subtasks, milestones, labels), checked against the installed Backlog.md version and its CLI output
<!-- AC:END -->
