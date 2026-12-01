---
id: TASK-150
title: >-
  Publish the crates from the release workflow through crates.io trusted
  publishing
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2026-11-29T16:04:00Z'
updated_date: '2026-12-01T02:05:00Z'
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01: the owner published 0.4.0 to crates.io from a local checkout, a one-off exception to decision-43, as with 0.2.0. crates.io now has alz 0.4.0, alz-core, alz-io and alz-target-claude 0.3.0, and alz-adapter 0.2.0 (checked through the crates.io API). AC #1 still needs the first CI publish, at the next tag, after trusted publishing is set up for the five crates and the local token is revoked.
<!-- SECTION:NOTES:END -->
