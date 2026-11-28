---
id: TASK-137
title: Prove the core merge laws with Kani for every small input
status: To Do
assignee: []
created_date: '2026-11-28T17:01:00Z'
labels:
  - area:rust
  - area:testing
milestone: m-3
dependencies: []
references:
  - docs/algebra.md
priority: low
type: task
ordinal: 238390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
docs/algebra.md states each merge structure's laws, and proptest samples 256 cases per law. Kani (model-checking.github.io/kani) can prove a law for every input up to a bound. Prove associativity, identity and, where stated, idempotence and monotonicity of Last, Replace, OrderedSet, ListEdit and Floor for bounded sizes, in harnesses beside the proptest laws. Out of scope: Tree::deep_merge, whose inputs are unbounded trees. A new dev tool needs a recorded decision first (record-decision skill).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A decision records Kani, its pinned version and how it runs (decision file)
- [ ] #2 A Kani harness per stated law of Last, Replace, OrderedSet, ListEdit and Floor passes for the bound it names (kani run in notes)
- [ ] #3 A mise task runs the harnesses, and CONTRIBUTING.md and docs/algebra.md say which laws are proved and to what bound (diff)
<!-- AC:END -->
