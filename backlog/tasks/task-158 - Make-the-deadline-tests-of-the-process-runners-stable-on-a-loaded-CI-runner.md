---
id: TASK-158
title: Make the deadline tests of the process runners stable on a loaded CI runner
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-30T12:30:00Z'
updated_date: '2026-11-30T14:17:00Z'
labels:
  - area:tests
  - flaky
dependencies: []
priority: medium
ordinal: 285390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Two process-timing tests fail now and then under load:
- crates/alz-test-support/tests/pty_run.rs::kills_a_program_that_never_ends_at_the_deadline_and_everything_it_started failed on ubuntu-latest in CI run 46417203456 (PR #69, a docs-only change; macOS passed).
- alz-io --test tool_runner (a_program_that_outruns_its_deadline...) failed once locally under load during TASK-151.2 and passed on rerun.
A flaky required check slows every merge and teaches people to ignore red CI.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each deadline test asserts on the behaviour (killed, and every child gone) without a tight wall-clock bound that a loaded runner can miss
- [ ] #2 Each test passes 50 runs in a row under parallel load locally (for example cargo test with --test-threads raised) and on CI
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30: a third flaky test on ubuntu-latest, in CI run 46434128809 (PR #75, README only): alz-test-support scratch_dir::tests::a_taken_name_is_skipped_and_the_folder_of_that_name_is_left_untouched (17 passed, 1 failed). It passes on the other runs. Likely a race on a shared temporary name between parallel tests.
<!-- SECTION:NOTES:END -->
