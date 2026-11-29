---
id: TASK-147
title: Decide whether and how to publish alz to crates.io from CI
status: In Progress
assignee:
  - '@gautamr'
created_date: '2026-11-29T13:06:00Z'
updated_date: '2026-11-29T16:04:00Z'
labels:
  - area:release
  - needs:owner-approval
milestone: m-3
dependencies:
  - TASK-55.8.4
priority: low
type: spike
ordinal: 248390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
crates.io would give cargo install alz and cargo binstall alz. The names alz, alz-core, alz-adapter, alz-target-claude and alz-io were free on 2026-11-28. Publishing alz means publishing every crate it depends on, which makes their APIs public in semver terms unless they are marked internal. Questions to settle and record as a decision: whether to publish at all or only reserve the names; which crates; how internal crates say they are not a stable API; publishing only from CI with crates.io trusted publishing (OIDC, no long-lived token) and how the first publish of a new crate is bootstrapped (verify on crates.io's docs; record what you find); and order with the GitHub release. Never publish from a laptop (decision-4).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A decision records the choice, with the crates.io facts it relies on and where they were read (decision file)
- [x] #2 If publishing: a task exists for the CI job, and the names are reserved or the reason they are not is recorded (task ID or decision)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Owner (2026-11-29): publish the five crates; first version locally with a token, then trusted publishing (decision-43). Prep PR: publish = true on five crates, alz-test-support by path only, metadata, allow-wildcard-paths in deny.toml. cargo publish --workspace --locked --dry-run passes (five crates packaged and verified, upload aborted); rust:check 2433 passed; rust:deny ok; alz:check passed.

CI job: TASK-150. The names are reserved by the first publish of 0.2.0.
<!-- SECTION:NOTES:END -->
