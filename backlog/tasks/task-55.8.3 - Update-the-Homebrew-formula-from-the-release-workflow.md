---
id: TASK-55.8.3
title: Update the Homebrew formula from the release workflow
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-11-24T17:45:00Z'
updated_date: '2026-11-28T17:18:00Z'
labels:
  - area:release
  - area:ci
milestone: m-7
dependencies:
  - TASK-55.8.2
parent_task_id: TASK-55.8
priority: medium
ordinal: 196390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-39: Homebrew is one of the two install paths. decision-41 (owner, 2026-11-28): the tap repository gautamr/homebrew-tap updates itself. A workflow in the tap, run by hand (workflow_dispatch) and on a schedule, reads the latest agent-layerz release, downloads each archive, verifies it with gh attestation verify against agent-layerz's release workflow and its SHA-256 against the release's sums, then writes Formula/alz.rb (on_macos/on_linux, on_arm/on_intel, one url and sha256 each, installing the one binary with no wrapper or script) and commits it with the tap's own workflow token. agent-layerz holds no credential to the tap. Untrusted input: the release's assets and notes, which the attestation and sums check. Out of scope: homebrew-core.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 brew install of that formula gives a working alz on macOS arm64 and Linux x86_64, and brew test runs alz --version (runs in notes)
- [ ] #2 After a release, the tap's workflow commits a formula naming each archive's URL and SHA-256 only after gh attestation verify passed for each (tap run and commit in notes)
- [ ] #3 The tap workflow refuses an archive whose attestation or SHA-256 does not verify (a run against a tampered copy, in notes)
- [ ] #4 actionlint and zizmor --pedantic pass on the tap's workflow, with actions pinned to commit SHAs (output in notes)
<!-- AC:END -->
