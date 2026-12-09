---
id: TASK-175.6
title: >-
  alz-core: absolute paths with drive letters and UNC, and account-folder
  comparison on Windows
status: Done
assignee:
  - '@implementer'
created_date: '2026-12-04T13:20:00Z'
updated_date: '2026-12-09T03:19:00Z'
labels:
  - area:rust
  - area:windows
milestone: m-9
dependencies:
  - TASK-175.5
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 315390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 2 of decision-46. AbsolutePath requires a leading '/' and HOME is the home folder today.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 AbsolutePath accepts drive-letter and UNC paths when built for Windows and strips a \\?\ prefix; Unix behaviour is unchanged
- [x] #2 Account-folder comparison on Windows is case-insensitive
- [x] #3 Property tests cover both, and mise run rust:check passes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04: built on feat/windows-absolute-paths (implementer). PathStyle::{Unix, Windows} inside AbsolutePath; Windows parsing of drive and UNC paths with \\?\ stripped and UNC separators normalised; device, drive-relative, root-relative and relative forms refused. Account-folder comparison on Windows: volume as a name, both separators, trailing dots and spaces trimmed, only the part before ':' (streams), names that trim to nothing kept so '..' removes them; mixed styles fail closed (count as touching). RealPathWalk keeps the style and volume of its input. Unix comparison was already case-insensitive (decision-37), unchanged; a property test compares it against the old algorithm. alz-io picks the native style in one place (native_path.rs), wired in account/home.rs, env.rs, resolve/folders.rs. Security review: no blocker; S1 to S4 and N6 fixed; N1 (loopback UNC), N2 (8.3 names), N4 (NTFS case folding) stated as limits in spec §9.1. Spec: Windows home folder is USERPROFILE (§7.13), Windows comparison rules and limits (§9.1), planned. Checks: rust:check 2813 passed, 0 failed (from 2781); rust:doc; Windows cargo check --tests 0 errors; Windows clippy -p alz -D warnings; alz:check byte-identical.

2026-12-09: merged in #116 (rebase) after all checks passed; main at 13e37d3.
<!-- SECTION:NOTES:END -->
