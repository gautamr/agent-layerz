---
id: TASK-55.8.3
title: Update the Homebrew formula from the release workflow
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2026-11-24T17:45:00Z'
updated_date: '2026-11-30T05:29:00Z'
labels:
  - area:release
  - area:ci
milestone: m-7
dependencies:
  - TASK-55.8.2
parent_task_id: TASK-55.8
priority: medium
ordinal: 196390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-39: Homebrew is one of the two install paths. decision-41 (owner, 2026-11-28): the tap repository gautamr/homebrew-tap updates itself. A workflow in the tap, run by hand (workflow_dispatch) and on a schedule, reads the latest agent-layerz release, downloads each archive, verifies it with gh attestation verify against agent-layerz's release workflow and its SHA-256 against the release's sums, then writes Formula/alz.rb (on_macos/on_linux, on_arm/on_intel, one url and sha256 each, installing the one binary with no wrapper or script) and commits it with the tap's own workflow token. agent-layerz holds no credential to the tap. Untrusted input: the release's assets and notes, which the attestation and sums check. Out of scope: homebrew-core.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 brew install of that formula gives a working alz on macOS arm64 and Linux x86_64, and brew test runs alz --version (runs in notes)
- [ ] #2 After a release, the tap's workflow commits a formula naming each archive's URL and SHA-256 only after gh attestation verify passed for each (tap run and commit in notes)
- [ ] #3 The tap workflow refuses an archive whose attestation or SHA-256 does not verify (a run against a tampered copy, in notes)
- [x] #4 actionlint and zizmor --pedantic pass on the tap's workflow, with actions pinned to commit SHAs (output in notes)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Tap workflow .github/workflows/update-formula.yml (schedule + workflow_dispatch with optional tag and publish inputs): verify job (contents: read) downloads the release, checks SHA256SUMS and runs gh attestation verify per archive; commit job (contents: write, default branch only) renders and commits Formula/alz.rb with the tap's own token.
2. Scripts in the tap: resolve-tag.sh (v<semver> check, latest final release), verify-release.sh, render-formula.sh. Tag only through env.
3. README for the tap. Lint with actionlint, zizmor --pedantic, shellcheck.
4. Test against a locally built fake release: render, ruby -c, brew style, tamper tests.
5. Open a PR in gautamr/homebrew-tap; do not merge. AC 1-3 need v0.2.0-rc.1 published and a run on the tap's main.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30, release-engineer. Tap work is written but NOT committed or pushed, and no pull request exists yet: the tap clone's git identity is the global one (a different email than the declared author identity), so by the rule I did not commit. Files are uncommitted in the working clone: .github/workflows/update-formula.yml, scripts/resolve-tag.sh, scripts/verify-release.sh, scripts/render-formula.sh, README.md (extended; LICENSE already existed).

State of upstream at the time: v0.2.0-rc.1 is not published (release run waiting for approval; `gh release view v0.2.0-rc.1` says not found), and there is no final release (`gh api repos/gautamr/agent-layerz/releases/latest` is 404). So AC #1, #2 and a real-asset run of #3 are NOT proven. The scheduled run ends with a notice, not a failure, while no final release exists (resolve-tag.sh exits 2).

Design: verify job (contents: read) downloads the 4 archives + SHA256SUMS with gh release download, then scripts/verify-release.sh checks per archive: sha256 equals the SHA256SUMS line; gh attestation verify --repo gautamr/agent-layerz --signer-workflow gautamr/agent-layerz/.github/workflows/release.yml --source-ref refs/tags/<tag> --deny-self-hosted-runners; tar -tzf lists alz-<version>-<target>/alz and nothing outside that folder (archive layout from scripts/release/package.sh). It writes the verified sums file only if all four pass. commit job (contents: write, only on the default branch, and not when publish=false) re-renders the formula from that file (render-formula.sh checks every value) and pushes with the tap's GITHUB_TOKEN passed through GIT_CONFIG_* env (checkout persist-credentials: false).

AC #4 (proved, locally, on the tap's workflow file):
- actionlint 1.7.12 -shellcheck <installed shellcheck 0.11.0>: no output, exit 0.
- zizmor 1.32.0 --pedantic (online and --offline): "No findings to report", exit 0. Actions pinned to the same full SHAs as release.yml (checkout 3d3c42e5 v7.0.1, upload-artifact cf430e03 v7.0.2, download-artifact 9000827c v8.0.2).
- shellcheck 0.11.0 on the three scripts: exit 0.

Local tests against a FAKE release (4 archives built with scripts/release/package.sh from a stub binary as version 0.2.0-rc.1, real SHA256SUMS; not attested):
- verify-release.sh on the untouched fake: sums pass, `gh attestation verify` gets HTTP 404 (no attestation), script exits 1 and writes no output file.
- archive with one byte appended: "the SHA-256 of ... is not the one in SHA256SUMS", exit 1, no output file.
- altered SHA256SUMS, extra file in the folder, tags v1.2 / v1.2.3+x / 1.2.3 / two-line tag / --repo=x / v01.2.3: all refused, exit 1.
- render-formula.sh on the fake sums: formula rendered, `ruby -c` Syntax OK, `brew style` (Homebrew 7.0.16, file under a Formula/ folder): no offenses. Malformed sum or three lines: refused.
- `brew audit --formula` could not run (Command Line Tools for Xcode 27 missing on this machine); `brew install` not run (would need a tap in the owner's Homebrew).
Not proven locally: a successful gh attestation verify on a real release, the formula installing, `brew test`.

2026-11-30: tap PR gautamr/homebrew-tap#1 merged by the owner. Dispatch on main with tag=v0.2.0-rc.1, publish=false (run 46359578358): 'verify the release' success, so the four real rc.1 archives passed SHA256SUMS and gh attestation verify with the tap's GITHUB_TOKEN; 'commit the formula' skipped as intended. The formula rendered locally from the rc.1 sums names the four URLs and sums. AC #1 and #2 wait for v0.2.0.
<!-- SECTION:NOTES:END -->
