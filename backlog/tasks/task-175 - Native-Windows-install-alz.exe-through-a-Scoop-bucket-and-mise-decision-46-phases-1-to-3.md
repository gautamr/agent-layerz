---
id: TASK-175
title: >-
  Native Windows install: alz.exe through a Scoop bucket and mise (decision-46
  phases 1 to 3)
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-04T13:18:00Z'
labels:
  - area:windows
  - area:release
milestone: m-9
dependencies: []
references:
  - backlog/decisions/decision-46
priority: high
type: feature
ordinal: 309390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Windows users can run alz only inside WSL2 today: crates/alz-io builds every file and git effect on rustix and Unix std APIs, so it does not compile for Windows. decision-46 (accepted 2026-11-30) plans a native port in three phases with no unsafe code in any alz crate, then a .zip release shipped through a self-updating Scoop bucket and mise's github backend. TASK-23's notes of 2026-11-30 hold the evidence: the compile check, the table of primitives with and without a safe std equivalent, and the channel comparison. Optional later work, not filed: Authenticode signing (owner said not now) and winget (needs a bot account and a decision).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 On Windows x64 and arm64, scoop bucket add plus scoop install alz installs alz.exe without admin rights, and alz --version prints the released version
- [ ] #2 mise use github:gautamr/agent-layerz installs the same alz.exe on Windows with no extra mise config
- [ ] #3 The capability tests of alz-io pass on a required windows-2025 CI job
<!-- AC:END -->
