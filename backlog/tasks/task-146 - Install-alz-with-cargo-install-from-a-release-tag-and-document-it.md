---
id: TASK-146
title: Install alz with cargo install from a release tag, and document it
status: To Do
assignee: []
created_date: '2026-11-29T13:06:00Z'
labels:
  - area:release
  - area:docs
milestone: m-7
dependencies:
  - TASK-55.8.2
priority: medium
type: task
ordinal: 247390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Rust users expect cargo install. Before alz is on crates.io, cargo can build it from the repository at a release tag: cargo install --locked --git https://github.com/gautamr/agent-layerz --tag v<version> alz. It needs Rust 1.100.0 or newer (decision-25). Verify it into a scratch --root, never into ~/.cargo, then add it to the README's Install section after the mise and Homebrew paths. Out of scope: crates.io (its own task).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 cargo install --locked --git ... --tag v0.2.0-rc.1 alz --root <scratch> gives an alz whose --version prints 0.2.0-rc.1 (run in notes)
- [ ] #2 README's Install section lists the command with the Rust version it needs (diff)
<!-- AC:END -->
