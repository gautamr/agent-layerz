---
id: TASK-187
title: >-
  Two flaky tests on main: the manifest-edit proptest writes true unquoted, and
  the design-lint doubling laws fail under CI load
status: Done
assignee:
  - '@claude'
created_date: '2027-01-01T07:01:00Z'
updated_date: '2027-01-01T07:18:00Z'
labels:
  - area:rust
dependencies: []
priority: low
type: bug
ordinal: 356390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The proptest the_manifest_edit_keeps_every_byte_outside_the_added_lines in crates/alz-core/src/adopt/tests.rs generates held directory names from [a-z]{1,6} and writes them as plain YAML list items into the manifest it feeds the edit. A name that YAML reads as another type (true, false, null) makes that input manifest invalid, so the test panics before it tests the edit. Seen 2027-01-01 from the stop hook run: minimal input held = ["true"]. The product is not affected: manifest_edit::scalar quotes a value that YAML would not read back as the same text.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The generator never writes a held name that YAML reads as a boolean or null, and the failing seed is kept in proptest-regressions
- [x] #2 mise run rust:check passes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2027-01-01: PR #138 CI on ubuntu also failed two doubling laws of TASK-185.15 (ratio just over 3 under parallel tests, e.g. 35 ms then 106 ms), as the security re-review had warned. The laws now time four times the input against eight times the time (linear about 4, a product term 16), renamed four_times_..._take_less_than_eight_times_the_time, and spec-coverage follows.

The B1-shape law is named four_times_the_contexts_and_design_elements_take_less_than_eight_times_the_time, to fit one line.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The held-name generator filters out true, false and null, which the test writes plain into its own input manifest; the failing seed is kept in crates/alz-core/proptest-regressions/adopt/tests.txt. No product change: manifest_edit::scalar already quotes such a value.
<!-- SECTION:FINAL_SUMMARY:END -->
