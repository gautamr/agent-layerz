---
id: TASK-55.8.4
title: Release the Rust alz as 0.2.0
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-11-24T17:45:00Z'
updated_date: '2026-11-28T17:17:00Z'
labels:
  - area:release
  - area:docs
  - needs:owner-approval
milestone: m-7
dependencies:
  - TASK-55.8.3
  - TASK-55.9
  - TASK-112
parent_task_id: TASK-55.8
priority: medium
ordinal: 197390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The first Rust release replaces the npm 0.1.0 for users. Its layer checks are stricter and its generated output differs from 0.1.0 (CHANGELOG.md Unreleased), and the npm install path is gone, so in 0.x it is a minor bump (the owner confirms the number; TASK-17 writes the policy down). Its notes and CHANGELOG.md describe every security fix it ships since 0.1.0, in wording and at a time the owner approves. README's install section then names the release binaries, Homebrew and the local install. Waits for R8 (TASK-55.9), so the release is the Rust-only alz proven by the spec tests.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 crates/alz has the version the owner chose, and the tag's release run publishes the four binaries with sums and attestations (release page)
- [ ] #2 Homebrew and the local install each give an alz whose --version prints that version (runs in notes)
- [ ] #3 CHANGELOG.md and the release notes describe every security fix shipped since 0.1.0, with the owner's approval of wording and timing in a comment
- [ ] #4 README's install section names only the release binaries, Homebrew and the local install (diff)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Owner (2026-11-24): the private security tasks are disclosed with the 0.2.0 release (a Security section in CHANGELOG and the release notes, optionally GitHub advisories); until then they stay private, then their files are committed and closed.

Owner (2026-11-26): the adapter contract (TASK-104 to TASK-112) ships before 0.2.0; the release waits for TASK-112. Autonomy and the WASM host follow in later releases.

README (TASK-131) already lists Homebrew, mise (github backend, mise use -g github:gautamr/agent-layerz) and from source, with Homebrew and mise marked 🔜 and the status table's Install row 🔜. At release: remove those markers, set the rows to ✅, and check that both commands install the release (release asset names must let mise's github backend pick one per OS and architecture). AC #4 should then also name mise.

Owner (2026-11-28): the version is 0.2.0. Readiness audit the same day found release blockers, tracked privately (TASK-95, TASK-142) and as missing neutral command tests in TASK-67, 75, 81, 90; the release waits for them and for the owner's approval of the Security section.
<!-- SECTION:NOTES:END -->
