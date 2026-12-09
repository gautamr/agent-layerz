---
id: TASK-178
title: >-
  Bump serde to 1.0.230 and serde_json to 1.0.157: RUSTSEC-2026-0649, 0650, 0659
  and the yanked serde 1.0.229
status: Done
assignee: []
created_date: '2026-12-09T03:33:00Z'
updated_date: '2026-12-09T03:34:00Z'
labels:
  - area:rust
  - area:supply-chain
dependencies: []
priority: high
ordinal: 328390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
cargo-deny fails every PR and main since 2026-12-08: three new advisories against serde_json 1.0.154 and serde/serde_core 1.0.229 yanked. Update the exact workspace pins and the lock.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 cargo-deny advisories pass
- [x] #2 mise run rust:check and mise run alz:check pass with byte-identical output
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-09: pins in Cargo.toml bumped, lock updated (serde, serde_core, serde_derive 1.0.230; serde_json 1.0.157). rust:deny ok, cargo audit clean, rust:check 2813 passed 0 failed, alz:check 67 files match. Exposure of released 0.6.0, by reading the advisories: 0649 needs RawValue from a Map and 0659 needs bool map keys, neither used; 0650 goes through serde_json's Value with the raw_value magic key, and alz reads JSON only through its own visitor in alz-core/src/json/load.rs (decision-33) with raw_value off, so most likely unaffected. Not proven by a test.
<!-- SECTION:NOTES:END -->
