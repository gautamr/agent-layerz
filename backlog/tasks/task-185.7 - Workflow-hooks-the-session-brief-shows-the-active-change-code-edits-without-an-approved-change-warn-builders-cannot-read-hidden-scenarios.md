---
id: TASK-185.7
title: >-
  Workflow hooks: the session brief shows the active change, code edits without
  an approved change warn, builders cannot read hidden scenarios
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:17:00Z'
updated_date: '2026-12-31T10:23:00Z'
labels:
  - area:rust
  - area:spec
dependencies:
  - TASK-185.6
  - TASK-185.14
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
- [ ] #2 An Edit or Write to code under a task whose change has not passed the design gate warns and names the gate; the warning does not block (decision-59)
- [ ] #3 Builder agents are denied every read of the hidden-scenario folders by Read, Grep, Glob and Bash, while QA and verify agents keep access; a hook test proves both
- [ ] #4 The target facts the hooks rely on are recorded in docs/target-facts.md, and a security review finds no blocker
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-31 (TASK-185.13, decision-59): the edit hook keys on the design gate, not the spec gate, so that no code is written before the design is approved; a fast-lane change is still never refused. Gate records are read by number 1 to 8 and by name (LAYERING-SPEC §7.15 "Gate records"), and a line whose name is not its number's counts as no record. The design gate counts as passed through a not-applicable record only on the fast lane (no proposal.md) and only when the record ends "; owner <comment link>", read at the last "; owner " of the line.

2026-12-31 (review of PR #132, decision-59): the fast lane is no longer exempt from the edit hook. A change has passed the design gate when the records of its spec gate and its design gate both count, and on the fast lane a design not-applicable record with the owner's link counts. A change is on the fast lane only when it meets SPEC136 (no proposal.md, one ADDED or MODIFIED requirement, a Board line in deltas.md), so deleting proposal.md lifts nothing. A fast-lane change is found from its task through that Board line. For any gate whose owner setting is true, a not-applicable record counts only with "; owner <comment link>"; "owner n/a" never counts, and the spec gate is never not applicable.

2026-12-31 (re-review of PR #132, decision-59): the first 2026-12-31 note above, which says "a change on the fast lane (gr-spec §6) is never refused", is superseded by the second; the fast lane gets no exemption from the edit hook. The hook fails closed: a change whose lane it cannot tell counts as on the full lane, and a gate record it cannot read, or cannot find, counts as not passed.
<!-- SECTION:NOTES:END -->
