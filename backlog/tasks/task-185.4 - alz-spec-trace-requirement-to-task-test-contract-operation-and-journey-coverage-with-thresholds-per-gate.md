---
id: TASK-185.4
title: >-
  alz spec trace: requirement to task, test, contract operation and journey
  coverage, with thresholds per gate
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
updated_date: '2026-12-31T09:59:00Z'
labels:
  - area:rust
  - area:cli
dependencies:
  - TASK-185.2
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 344390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The plan-ready and verified gates both ask a coverage question: is every requirement covered by a task, a test and a contract operation, and is anything built that no requirement asks for. Answering it by reading files is slow and agents get it wrong; a deterministic report makes the gates checkable in CI and gives the owner one view.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz spec trace links each requirement to the board tasks that cover it, the tests named or tagged with its id, the OpenAPI operations whose x-req names it, and the Arazzo journeys that call those operations
- [ ] #2 It writes a JSON report and a Markdown report, and lists every requirement without a test, operation without a requirement and task without a requirement
- [ ] #3 It exits non-zero when coverage is below the threshold the workflow section sets for the gate being checked
- [ ] #4 Board files, test sources and contract files are read as untrusted content within size bounds, without following links; a security review finds no blocker
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-31 (TASK-185.13, decision-59): there is no design coverage measure. That every ADDED and MODIFIED requirement is addressed by design.md is lint rule SPEC173 at the design gate, all or nothing, so no threshold or override can lower it, and trace does not read design.md. The gates renumber (design is gate 3, plan 5, verify 7), but --gate still takes the ids plan and verify, and the coverage measures stay on those two gates. Use workflow::Gate (TASK-185.14 makes it the one gate type) rather than a list of your own.
<!-- SECTION:NOTES:END -->
