---
id: TASK-174
title: >-
  The pty_run test that closes the input early fails about 1 run in 15 on macOS:
  setting up the pseudo-terminal returns os error -6
status: To Do
assignee: []
created_date: '2026-12-03T16:45:00Z'
labels:
  - area:test
  - area:rust
dependencies: []
priority: medium
ordinal: 308390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Seen twice on 2026-12-03 in the Stop hook's cargo test on macOS, the second time with nothing else running: reports_the_exit_code_when_the_input_closes_before_the_program_has_ended (crates/alz-test-support/tests/pty_run.rs) panicked at line 93 because the driver printed 'pty-run: cannot set up the pseudo-terminal: Unknown error: -6 (os error -6)' instead of 'ready'. Measured: 2 failures in 30 runs of that test alone, 0 in 15 runs of the whole file. The test runs 16 threads of 5 drivers each, so up to 16 terminals are opened at once; setup is openpt, grantpt, unlockpt and ptsname through rustix (crates/alz-test-support/src/pty/terminal.rs:31-37). kern.tty.ptmx_max is 511, so the system limit is not reached. A negative errno suggests a raw return value passed through as an error by one of those calls on macOS; the cause is not yet known. Related: TASK-158 and TASK-164 (other tests that are flaky under load).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The failing call and the meaning of -6 are found and recorded in the task notes
- [ ] #2 The driver or the test no longer fails for that reason: a fix of the setup, a retry limited to that error, or less concurrency that still exercises the race the test is about
- [ ] #3 The test passes 200 runs in a row on macOS, and the CI runs stay green
<!-- AC:END -->
