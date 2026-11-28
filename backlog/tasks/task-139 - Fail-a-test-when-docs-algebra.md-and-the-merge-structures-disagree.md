---
id: TASK-139
title: Fail a test when docs/algebra.md and the merge structures disagree
status: To Do
assignee: []
created_date: '2026-11-28T17:02:00Z'
labels:
  - area:rust
  - area:docs
  - area:testing
milestone: m-3
dependencies: []
references:
  - docs/algebra.md
  - docs/spec-coverage.md
priority: low
type: task
ordinal: 240390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
docs/algebra.md names each structure, its source file and the property tests behind each law and refusal. Nothing stops the page from naming a file or test that was renamed or removed. docs/spec-coverage.md already has a guard test of this kind; give docs/algebra.md one too.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A test fails when a source path or test name in docs/algebra.md does not exist in the workspace (the test, and a failing run with a renamed name in notes)
- [ ] #2 A test fails when a public structure in crates/alz-core/src/merge/algebra/ is missing from the page's table (test)
<!-- AC:END -->
