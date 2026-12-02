---
id: TASK-164
title: Make the twelve-concurrent-allows test stable under load
status: To Do
assignee: []
created_date: '2026-12-02T01:16:00Z'
labels:
  - area:tests
  - flaky
dependencies: []
ordinal: 299390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
2026-12-02: crates/alz/tests/account_allow.rs twelve_concurrent_allows_leave_one_sorted_entry_per_root_and_remove_takes_only_its_own failed once in the Stop hook's full workspace test run on main c60f44d, while several other cargo builds and test suites ran on the same machine: 'no "Type client-a " on stderr: "not confirmed; nothing changed"' (account_allow.rs:247). It passed 5/5 when run alone. The driver waits a fixed 150 ms after seeing a question before typing (wait_for_stderr), because alz discards typed-ahead input right after writing the question; with twelve alz processes and a loaded machine, that margin is a wall-clock bet. Same class as TASK-158.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The test no longer depends on a wall-clock margin between alz writing a question and the test typing the answer (for example, alz signals when it has discarded typed-ahead input, or the driver retries on a not-confirmed run it caused)
- [ ] #2 The test passes 50 times in a row at --test-threads=16 on a loaded machine, and alz's behaviour for a person is unchanged
<!-- AC:END -->
