---
id: TASK-180.2
title: Parse and validate the docs section of layer.yaml
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-21T14:14:00Z'
updated_date: '2026-12-22T19:41:00Z'
labels:
  - area:rust
  - area:spec
milestone: m-6
dependencies:
  - TASK-180.1
parent_task_id: TASK-180
priority: high
type: feature
ordinal: 332390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The docs section is read from layer.yaml, which is untrusted repository content, so it is validated before any rule runs. Behaviour of manifests without the section must not change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz-core parses the docs section into a typed value; an unknown key, an unknown role, an invalid glob, an invalid ID pattern, a folder outside the repository and an allow-list entry without a reason are each rejected with the spec's error, with a test each (test names)
- [ ] #2 A manifest without a docs section builds and checks exactly as before: output for every existing fixture is byte-identical (test name)
- [ ] #3 A docs section in a layer's layer.yaml (not the repository's own manifest) is refused with the spec's error, with a test (test name)
- [ ] #4 alz lint reports docs section errors (test name)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
AC #3 reworded on 2026-12-23: decision-55 (accepted) lets only the repository's own layer.yaml set docs, so a layer's docs section is refused instead of merged.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-21T14:44:00Z

---

decision-55 (proposed) and spec §5.2 "The docs section" define this task. Point 1 recommends that only the repository manifest sets docs, so AC #3 (a lower layer cannot lift a rule a higher layer set) would become "docs in a layer layer.yaml is an unknown field and refused"; the owner decides (question 1 on TASK-180.1).

---
<!-- COMMENTS:END -->
