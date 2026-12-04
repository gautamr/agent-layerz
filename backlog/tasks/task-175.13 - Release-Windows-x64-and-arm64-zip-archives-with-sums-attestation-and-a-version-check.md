---
id: TASK-175.13
title: >-
  Release: Windows x64 and arm64 zip archives with sums, attestation and a
  --version check
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-04T13:21:00Z'
labels:
  - area:release
  - area:ci
  - area:windows
milestone: m-9
dependencies:
  - TASK-175.12
parent_task_id: TASK-175
priority: high
type: feature
ordinal: 322390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Phase 3 of decision-46 (owner answer Q6: both architectures). release.yml builds four .tar.gz archives and expects exactly four.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 release.yml builds x86_64-pc-windows-msvc on windows-2025 and aarch64-pc-windows-msvc on windows-11-arm with the CRT linked statically, packaged as .zip holding alz.exe, LICENSE and README.md
- [ ] #2 Both zips are in SHA256SUMS, attested, and their alz.exe --version is checked natively; the expected archive count is six
- [ ] #3 decision-25's target list is amended by a new decision; CHANGELOG entry
<!-- AC:END -->
