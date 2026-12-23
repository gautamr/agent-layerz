---
id: TASK-183
title: Run the changelog reconcile in pull-request CI from a verified arz release
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-23T11:10:00Z'
labels:
  - area:release
  - area:ci
milestone: m-2
dependencies:
  - TASK-182
priority: low
type: chore
ordinal: 339390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The reconcile of the release pull request runs locally until arz publishes release binaries with checksums and attestations (ARZ-10 on the agent-releasez board). The release workflow installs only pinned, verified tools, so CI waits for that release instead of building arz from source.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A pull request that touches crates/alz/Cargo.toml runs the reconcile with an arz release whose checksum and attestation CI verifies, pinned by version and checksum
- [ ] #2 mise run workflows:lint passes and the job holds no token or secret
<!-- AC:END -->
