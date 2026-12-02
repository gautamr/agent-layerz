---
id: TASK-153.9.5.4
title: >-
  README and teammate guide: the two memory modes and switching without losing
  notes
status: To Do
assignee: []
created_date: '2026-12-02T01:07:00Z'
updated_date: '2026-12-02T01:40:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9.5
ordinal: 298390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-52 (a). Explain project and account mode, the opt-out line, alz memory use, and switching both ways with alz memory migrate (--to account), so no notes are lost; Windows steps marked UNVERIFIED until TASK-151.8.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The README and the teammate guide explain both modes and how to switch without losing notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-02 (@implementer, from the review of TASK-153.9.5.1) Document in the README and the teammate guide: a note copied to the other side and edited there before the next copy back leaves one extra note on the first side (kept both, named <stem>.alz-<h>.md, with an index line); copying again adds nothing, so the two sides converge. Nothing is lost and nothing is overwritten.
<!-- SECTION:NOTES:END -->
