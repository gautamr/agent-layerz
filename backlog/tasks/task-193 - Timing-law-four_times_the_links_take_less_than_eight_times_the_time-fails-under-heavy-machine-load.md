---
id: TASK-193
title: >-
  Timing law four_times_the_links_take_less_than_eight_times_the_time fails
  under heavy machine load
status: To Do
assignee: []
created_date: '2027-01-02T02:43:00Z'
labels:
  - area:rust
milestone: m-6
dependencies: []
priority: medium
type: bug
ordinal: 366390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found 2027-01-02 on main (f14aa74), in the Stop hook run while a release build ran at load average 28: spec::tests::archive_laws::four_times_the_links_take_less_than_eight_times_the_time failed with "2000: 62.611834ms, four times that: 514.913167ms" (8.2x). Rerun alone, it passed three times out of three. The growth laws take the best of five runs with a 50 ms floor under one_timing_at_a_time(), but a noisy machine can still stretch the large run. Make the law robust (counted work instead of wall time for this law, as other laws bound counted work at 5x, or interleaved runs) without weakening what it proves.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The law proves the same linear-growth claim and passes under load (for example, run alongside cargo build --release) ten times in a row; the method is recorded in the notes
- [ ] #2 rust:check passes
<!-- AC:END -->
