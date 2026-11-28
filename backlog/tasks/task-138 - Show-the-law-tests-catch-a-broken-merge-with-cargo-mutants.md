---
id: TASK-138
title: Show the law tests catch a broken merge with cargo-mutants
status: To Do
assignee: []
created_date: '2026-11-28T17:02:00Z'
labels:
  - area:rust
  - area:testing
milestone: m-3
dependencies: []
references:
  - docs/algebra.md
priority: low
type: task
ordinal: 239390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A property test proves little if a changed merge still passes it. cargo-mutants (mutants.rs) changes the code and reports mutants no test kills. Run it over crates/alz-core/src/merge/, kill or justify each surviving mutant, and decide whether it runs in CI (for example weekly) or locally. A new dev tool needs a recorded decision first.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A decision records cargo-mutants, its pinned version and where it runs (decision file)
- [ ] #2 A cargo-mutants run over crates/alz-core/src/merge/ leaves no surviving mutant without a written reason (run summary in notes)
- [ ] #3 A mise task runs it, and CONTRIBUTING.md says when to run it (diff)
<!-- AC:END -->
