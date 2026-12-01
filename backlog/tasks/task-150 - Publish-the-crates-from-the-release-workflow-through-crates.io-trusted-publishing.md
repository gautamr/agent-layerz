---
id: TASK-150
title: >-
  Publish the crates from the release workflow through crates.io trusted
  publishing
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2026-11-29T16:04:00Z'
updated_date: '2026-11-30T17:45:00Z'
labels:
  - area:release
  - area:ci
milestone: m-7
dependencies:
  - TASK-147
priority: medium
type: task
ordinal: 251390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-43: after the owner's first local publish and the trusted-publishing setup on crates.io, CI publishes every later version. Add a job to release.yml, after the GitHub release, in the release environment with id-token: write, that gets a short-lived token from rust-lang/crates-io-auth-action (pinned to a SHA) and runs cargo publish --workspace --locked from the tagged commit. A pre-release tag skips crates.io unless the owner decides otherwise. No stored token.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A tag run publishes the five crates through trusted publishing with no stored token (crates.io versions and run link)
- [ ] #2 mise run workflows:lint passes and the action is pinned to a commit SHA
<!-- AC:END -->
