---
id: TASK-163
title: 'CI: retry the supply-chain tool install when a download fails its checksum'
status: Done
assignee:
  - '@release-engineer'
created_date: '2026-12-01T13:21:00Z'
updated_date: '2026-12-01T13:29:00Z'
labels:
  - area:ci
dependencies: []
ordinal: 294390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
On 2026-12-01 the supply-chain job failed twice (main f735cd6, PR #92) because mise refused cargo-audit 0.23.0: the downloaded file's sha256 differed from mise.lock, and differed between the two runs (90a0835a..., e04cbba1...). The pin is right: GitHub's asset digest and a fresh local download both match mise.lock (b7799353...). So a download arrives damaged now and then; a re-run passes. A retry that clears mise's downloads keeps the checksum check on every attempt.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The supply-chain job retries the mise install of its tools up to three times, clearing mise's download folder between attempts, and still verifies every download against mise.lock
- [x] #2 mise run workflows:lint passes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-01: the supply-chain job now sets up mise without installing, then runs mise install --locked for its three tools up to three times, clearing the download folder between attempts. actionlint (with shellcheck 0.11.0) and zizmor --pedantic --offline: no findings.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
The supply-chain job sets up mise without installing, then runs mise install --locked for its tools up to three times, clearing the download folder between attempts. On this PR's own CI run the first attempt failed its checksum and the second passed, so the retry is proven in CI. actionlint and zizmor --pedantic: no findings.
<!-- SECTION:FINAL_SUMMARY:END -->
