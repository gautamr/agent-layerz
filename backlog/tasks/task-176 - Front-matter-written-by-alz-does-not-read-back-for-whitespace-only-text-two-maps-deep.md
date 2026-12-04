---
id: TASK-176
title: >-
  Front matter written by alz does not read back for whitespace-only text two
  maps deep
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-04T13:57:00Z'
labels:
  - area:rust
  - discovered
dependencies: []
priority: high
type: bug
ordinal: 326390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 2026-12-04 in CI (rust ubuntu-latest, run 47348148813, PR #108, which changes no Rust): the property test markdown::tests::a_generated_document_reads_back_as_the_mapping_and_the_body_it_was_written_from in crates/alz-core/src/markdown/tests.rs failed after 251 successes. Minimal failing input: entries = { "a": Map([("a", Map([("a", Text(" \t\n"))]))]) }, body = "". So a text value made only of a space, a tab and a newline, nested two maps deep, is not read back as the value it was written from. The previous run on the same code passed, so the generator rarely reaches it. Generated agent and skill front matter could then change meaning on the next read, which matters for determinism.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A unit test with the minimal input above fails before the fix and passes after
- [ ] #2 The property test runs with a pinned regression seed for this case (proptest-regressions) and passes
- [ ] #3 mise run rust:check passes
<!-- AC:END -->
