---
id: TASK-175.1
title: 'CI: cross-check the pure crates for x86_64-pc-windows-msvc on ubuntu'
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2026-12-04T13:20:00Z'
updated_date: '2026-12-04T13:57:00Z'
labels:
  - area:ci
  - area:windows
milestone: m-9
dependencies: []
parent_task_id: TASK-175
priority: high
type: task
ordinal: 310390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 1 of decision-46. alz-core, alz-adapter and alz-target-claude build for Windows today (TASK-23 notes, 2026-11-30); nothing stops a change from breaking that before the port lands.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 rust.yml has a job on a named ubuntu runner that adds the x86_64-pc-windows-msvc target in the job (as decision-42 does for other targets) and runs cargo check --locked --target x86_64-pc-windows-msvc -p alz-core -p alz-adapter -p alz-target-claude
- [ ] #2 The job passes on main and is listed in the required checks
- [x] #3 mise run workflows:lint passes
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. mise task rust:check-windows: refuse with a clear message when the pinned toolchain lacks the x86_64-pc-windows-msvc standard library, else cargo check --locked for alz-core, alz-adapter and alz-target-claude. 2. rust.yml job windows-cross-check on ubuntu-24.04: pinned mise, rustup target add in the job (as release.yml does), rust-cache, then the task. 3. Lint the workflows. 4. Owner adds the job to the required checks after it passes on main.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-04: built. Local evidence on macOS with the pinned 1.100.0: mise run rust:check-windows exits 0 (alz-core, alz-adapter, alz-target-claude checked for x86_64-pc-windows-msvc). actionlint (with shellcheck 0.11.0 and without) and zizmor --pedantic --offline report no findings; mise run workflows:lint itself fails locally only because a stray global shellcheck shim has no version set, which the CI runner does not have. Not done: the commands table in .layer/instructions/50-repo.md is unchanged, because rebuilding the generated files would also pull in the newer local personal layer; mise tasks lists the new task. AC #1 waits for the job on main; AC #2 needs the owner to add 'pure crates build for Windows' to the branch's required checks.

2026-12-04, owner request: rust.yml also gets the job 'alz.exe build progress (windows-2025)'. It builds the whole alz.exe (dist profile, static CRT, --keep-going) on a real Windows runner, writes the error count to the job summary and a warning, and always passes. Once the build succeeds it runs alz.exe --version and uploads alz.exe as a 14-day workflow artifact (not a release). It uses rustup with the version read from mise.toml; the pinned mise on Windows is TASK-175.12. actionlint (with shellcheck 0.11.0) and zizmor --pedantic report no findings.

2026-12-04: the windows-2025 job passes and reports 'alz.exe does not build on Windows yet: 64 compiler errors' (run 47348148813), the same count as a local cross-check. Earlier runs found TASK-175.16 (long paths break the clone) and two bugs in the job's own counting, fixed. In the same run, rust (ubuntu-latest) failed on an unrelated property test in alz-core, filed as TASK-176.
<!-- SECTION:NOTES:END -->
