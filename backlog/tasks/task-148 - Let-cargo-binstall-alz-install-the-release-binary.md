---
id: TASK-148
title: Let cargo binstall alz install the release binary
status: To Do
assignee: []
created_date: '2026-11-29T13:06:00Z'
updated_date: '2026-11-29T13:06:00Z'
labels:
  - area:release
milestone: m-3
dependencies:
  - TASK-147
priority: low
type: task
ordinal: 249390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
cargo-binstall installs a crate's prebuilt binary from its GitHub release instead of compiling. It needs [package.metadata.binstall] in crates/alz/Cargo.toml naming the archive URL and layout (alz-<version>-<target>.tar.gz holding alz-<version>-<target>/alz). It reads the crate from crates.io, so it depends on the crates.io decision.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 crates/alz/Cargo.toml has binstall metadata matching the release archives (diff)
- [ ] #2 cargo binstall alz --root <scratch> installs the released binary without compiling (run in notes)
<!-- AC:END -->
