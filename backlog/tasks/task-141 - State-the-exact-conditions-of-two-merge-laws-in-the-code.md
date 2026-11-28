---
id: TASK-141
title: State the exact conditions of two merge laws in the code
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
type: chore
ordinal: 242390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two gaps found while writing docs/algebra.md (TASK-7): the module doc of crates/alz-core/src/merge/settings/laws.rs says the deep merge is idempotent without the condition the tests use (lists without repeated items), and ListEdit's identity is tested only after applying an edit, not as an equality of edits.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The module doc of merge/settings/laws.rs states idempotence with its condition, as docs/algebra.md does (diff)
- [ ] #2 ListEdit has a property test that the empty edit is a two-sided identity of composition as values, or its doc says why only applied results are compared (test or doc diff)
<!-- AC:END -->
