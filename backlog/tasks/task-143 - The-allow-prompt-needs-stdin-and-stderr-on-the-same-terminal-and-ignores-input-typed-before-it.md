---
id: TASK-143
title: >-
  The allow prompt needs stdin and stderr on the same terminal and ignores input
  typed before it
status: Done
assignee:
  - '@implementer'
created_date: '2026-11-28T17:19:00Z'
updated_date: '2026-11-29T13:07:00Z'
labels:
  - area:security
  - area:rust
milestone: m-7
dependencies: []
priority: high
type: task
ordinal: 244390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Hardening of the person-only confirmation prompt of alz account allow (crates/alz-io/src/terminal.rs, spec §7.13) before 0.2.0.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The prompt refuses when stderr is not a terminal or not the same terminal device as stdin (pty tests)
- [x] #2 Input typed before the question appears is discarded and never confirms (pty test)
- [x] #3 Spec §7.13 states both rules, approved by the owner in the pull request
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Core: a typed Terminals fact (same terminal, standard error elsewhere, standard input not a terminal) replaces the bool of the person decision; the refusal names the new reason.
2. alz-io: compare stdin and stderr devices with fstat (st_rdev/st_dev/st_ino) through rustix; set the terminal mode with the flush action so typed-ahead input is discarded.
3. pty-run gets an option that puts standard error on the terminal too; tests written first (refusal with stderr on a pipe, typed-ahead input never confirms), then the code.
4. Spec §7.13 and §10.3 state both rules; run rust:check and rust:doc.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Core: TerminalFault (input not a terminal; standard error not the terminal of standard input) replaces the bool of the person decision. alz-io: one_terminal compares the open descriptors of stdin and stderr with isatty and fstat (st_rdev, st_dev, st_ino) through rustix; the terminal mode is set with OptionalActions::Flush so earlier typing is discarded. The note of alz build keeps its own condition (standard input only). Test driver: pty-run gets --stderr-on-terminal and --stderr-on-another-terminal. Existing pty tests now pass --stderr-on-terminal, and the test that expected an answer typed ahead to be read now expects it discarded. Spec §7.13, §9 table, §10.3 and §13 item 20 changed. Checks run: mise run rust:check (exit 0), mise run rust:doc (exit 0), terminal pty tests five times in a row.

Owner approved the §7.13 wording in session on 2026-11-29 and #60 was merged (2a890a0).
<!-- SECTION:NOTES:END -->
