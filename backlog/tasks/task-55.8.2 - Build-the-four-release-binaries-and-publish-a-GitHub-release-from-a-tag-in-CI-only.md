---
id: TASK-55.8.2
title: >-
  Build the four release binaries and publish a GitHub release from a tag, in CI
  only
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2026-11-24T17:44:00Z'
updated_date: '2026-11-30T05:29:00Z'
labels:
  - area:release
  - area:ci
  - area:rust
milestone: m-7
dependencies:
  - TASK-55.8.1
parent_task_id: TASK-55.8
priority: medium
ordinal: 195390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-39 and decision-25: alz ships as prebuilt binaries for aarch64-apple-darwin, x86_64-apple-darwin and static x86_64- and aarch64-unknown-linux-musl, published as a GitHub release by CI only; decision-4's CI-only rule carries over without npm. Before relying on them, verify and record (docs/target-facts.md or a decision) how musl is built (for example cargo-zigbuild or cross), each target's current Rust support tier, and the runner images used. Untrusted input: the tag name and the tagged commit's content. The release job runs only for tags v<semver> whose version equals crates/alz's, is the only job with contents: write, and uses no long-lived token. Out of scope: Homebrew and the first real release.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A pushed tag v<version> builds the four targets with --locked in CI and refuses a tag whose version differs from crates/alz's (a run and a mismatched tag failing, in notes)
- [x] #2 Each release archive has a SHA-256 sum and a GitHub artifact attestation, and the Linux binaries are statically linked (file and gh attestation verify output in notes)
- [ ] #3 The release is created only after the owner approves the release environment, actions are pinned to commit SHAs, and mise run workflows:lint passes
- [x] #4 A pre-release tag produces a GitHub pre-release whose binaries print their version on macOS arm64 and Linux x86_64 (runs in notes)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-28 (release-engineer): workflow .github/workflows/release.yml, scripts in scripts/release/, [profile.dist] in Cargo.toml, task dist:build in mise.toml, decision-42 (proposed: musl method, support tiers, runner images). Pull request 58 (draft).

Build proof without a tag: run https://github.com/gautamr/agent-layerz/actions/runs/46170419388 (pull_request): validate and all four builds succeeded, the release job was skipped (no tag). Runners: macos-26 (both Apple targets), ubuntu-24.04 (x86_64 musl), ubuntu-24.04-arm (aarch64 musl). The rust.yml run of the same commit (46170419378) is green too.

file of each binary (from the run):
- aarch64-apple-darwin: Mach-O 64-bit executable arm64 (minos 11.0), 4.8 MB
- x86_64-apple-darwin: Mach-O 64-bit executable x86_64 (min macOS 10.12), 5.7 MB; alz --version ran under Rosetta
- x86_64-unknown-linux-musl: ELF 64-bit LSB pie executable, x86-64, static-pie linked, stripped; ldd: statically linked
- aarch64-unknown-linux-musl: ELF 64-bit LSB executable, ARM aarch64, statically linked, stripped; ldd: not a dynamic executable
alz --version printed "alz 0.1.0" for all four, and the workflow checks that it equals the validated version. The archives alz-0.1.0-<target>.tar.gz and their .sha256 files were downloaded from the run and the sums check out. The Linux jobs also fail if readelf shows a NEEDED entry or an interpreter.

Verified locally: the tag check against a table (accepts v0.1.0 and, with a temporary crate version, v0.2.0-rc.1; refuses a different version, no leading v, leading zeros, build metadata, trailing space, a line break, shell metacharacters), changelog-section.sh, package.sh (layout and sum), the jq filter of check-environment.sh, shellcheck of the scripts, mise run workflows:lint (with a real shellcheck on PATH: the local mise shim for shellcheck has no version set), mise run rust:check. In the pull request run the environment check read the release environment with the workflow token: "release has 1 required reviewer(s)", so that API read works with the default token.

Choices: native builds (decision-42). rustup target add in the job instead of mise's targets option, because the option changes the rust entry of mise.lock (MISE_LOCKED then fails with "not in the lockfile", and mise lock leaves the old entry beside the new one) and would add the targets to every rust.yml job. No linux-arm64 lockfile platform was needed: the arm64 Linux job installed rust with MISE_LOCKED=1. The new pinned mise linux-arm64 sha256 (0ef0a778...) is the binary hash that the official SHASUMS256.txt lists. Rust tiers (doc.rust-lang.org/rustc/platform-support.html, read 2026-11-28): aarch64-apple-darwin tier 1 with host tools; x86_64-apple-darwin and both musl targets tier 2 with host tools (musl 1.2.5).

Not yet proven, so ACs #1 to #4 stay unchecked: refusal of a mismatched tag on a pushed tag, the default-branch check on a tag, attest-build-provenance, gh attestation verify, gh release create and edit, the pre-release flag, the approval of the release environment with its v* tag policy, and mise's github backend choosing an archive. The release environment (TASK-55.8.1) already exists with one required reviewer and a v* tag policy.

2026-11-30, release v0.2.0-rc.1 (run 46268140183, approved by the owner in the release environment): a GitHub pre-release with the four archives, a .sha256 each and SHA256SUMS. shasum -a 256 --check SHA256SUMS: four OK. gh attestation verify <archive> --repo gautamr/agent-layerz --signer-workflow gautamr/agent-layerz/.github/workflows/release.yml --source-ref refs/tags/v0.2.0-rc.1 --deny-self-hosted-runners: all four pass. file: x86_64-unknown-linux-musl 'static-pie linked', aarch64-unknown-linux-musl 'statically linked'. Version printed: macOS arm64 through mise exec github:gautamr/agent-layerz@0.2.0-rc.1 -- alz --version -> 'alz 0.2.0-rc.1' (mise picked the aarch64-apple-darwin asset); Linux x86_64 in the run's build job step 'Run alz --version' -> 'alz 0.2.0-rc.1'. Tag v0.2.0 created on 95896aa (main) the same day; its run is 46359854793.
<!-- SECTION:NOTES:END -->
