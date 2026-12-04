---
id: TASK-175.3
title: >-
  alz-io: put the rustix and Unix std calls behind one internal primitives seam,
  Unix only
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-04T13:20:00Z'
updated_date: '2026-12-04T16:52:00Z'
labels:
  - area:rust
  - area:windows
milestone: m-9
dependencies: []
parent_task_id: TASK-175
priority: high
type: task
ordinal: 312390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 1 of decision-46. 25 alz-io source files call rustix directly. A Windows implementation needs one place to plug in. Behaviour must not change.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Every rustix, std::os::unix and std::os::fd call in alz-io's non-test code sits in one internal module; capability types call only that module
- [x] #2 doc-6 names the primitives and the capability that uses each
- [x] #3 mise run rust:check passes with no test changed, and mise run alz:check shows byte-identical output
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04: built on feat/alz-io-platform-seam. alz-io reaches the OS only through crates/alz-io/src/sys (sys/unix holds the rustix code; sys/windows compiles and fails closed with 'not supported on Windows yet (TASK-175)'). Extended scope at the owner's request ('fix for windows build'): cargo check --locked --target x86_64-pc-windows-msvc -p alz now gives 0 errors (from 64), Windows clippy -D warnings is clean. Evidence: mise run rust:check exit 0 (implementer); mise run alz:check 'check passed: 67 generated files match the layers and the lock' and mise run rust:deny ok (coordinator, re-run); no unsafe; rustix now a cfg(unix) dependency, Cargo.lock unchanged. Small Unix changes, all judged safe by the security review: O_NONBLOCK on every child-folder open, O_NOFOLLOW on the root open, lstat through rustix in path_status, ErrorKind instead of Errno in canonical()/is_absent(), std::env::split_paths for PATH, NotOwned when the user id is unknown. Review: no blocker; notes moved to TASK-175.7 and 175.10, and the pre-existing FIFO issue filed as TASK-177. doc-6 has section 3.7.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
alz-io reaches the OS only through the sys seam; sys/windows compiles and fails closed, so alz.exe compiles and links on windows-2025 (merged in #111, security-reviewed, no blocker). Unix behaviour unchanged; rust:check, rust:doc, alz:check and rust:deny pass. Follow-ups: TASK-175.7 (reads outside the seam, narrow the Windows lint expectation), 175.10 (spawn hazards), TASK-177 (FIFO hang).
<!-- SECTION:FINAL_SUMMARY:END -->
