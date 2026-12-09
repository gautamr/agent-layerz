---
id: TASK-179
title: >-
  Release: .deb and .rpm packages for Linux x86_64 and arm64, with sums,
  attestation and an install check
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2026-12-09T04:08:00Z'
updated_date: '2026-12-09T04:57:00Z'
labels:
  - area:release
  - area:linux
milestone: m-2
dependencies: []
priority: medium
ordinal: 329390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner chose option 1 on 2026-12-09: attach a .deb (and an .rpm) to each GitHub release so Debian and Ubuntu users can run sudo apt install ./alz_<version>_amd64.deb. Packages wrap the same static musl binary the archives carry; no APT repository and no signing key (option 2, later, only if people ask). Tool per decision-54.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Each release carries alz_<version>_amd64.deb, alz_<version>_arm64.deb and matching .rpm files built by nfpm from the binary of the native build job, listed in SHA256SUMS and covered by the build attestation
- [ ] #2 CI installs the .deb on Ubuntu with apt and the .rpm on a Fedora container, runs alz --version and checks the version, and removes the package cleanly
- [ ] #3 The release dry run on main builds and checks the packages without publishing anything
- [x] #4 Packages are reproducible: the same commit and SOURCE_DATE_EPOCH give byte-identical files
- [x] #5 README Install has a Debian/Ubuntu and a Fedora/RHEL row; the Features table marks the packages
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
decision-54 (proposed): nfpm, four packages, no repository yet.

Implemented on branch feat/linux-packages (2026-12-09).
- Pinned aqua:goreleaser/nfpm 2.49.0 in mise.toml; mise.lock has linux-x64, linux-arm64 and macos-arm64 checksums (cosign-verified at lock time; they equal nfpm's published checksums.txt). Locking on this macOS host fails (mise's TLS client cannot reach the Sigstore TUF CDN, which needs TLS 1.3), so `mise lock` ran in an Ubuntu arm64 container with the pinned mise 2026.9.1.
- scripts/release/nfpm.yaml (config), package-linux.sh (builds the .deb and .rpm of one architecture from the build job's binary, with a .sha256 each) and check-package.sh (installs with apt or dnf, checks metadata, contents, no scripts, alz --version, removal).
- release.yml: each Linux build job installs nfpm, packages with SOURCE_DATE_EPOCH = git commit time, builds a second time and cmp's, installs the .deb with apt on its own runner (ubuntu-24.04 and ubuntu-24.04-arm), installs the .rpm with dnf in registry.fedoraproject.org/fedora:45 pinned by digest (docker run on the same runner), then uploads dist/ with the archive. The release job checks the exact set of 8 files, writes SHA256SUMS over all of them (so the existing attest step covers them), verifies attestations for all and uploads packages. Pull request and manual dry runs run the same build job and publish nothing.
- README Install section and Features row (marked coming with the next release), CHANGELOG Unreleased, CONTRIBUTING Releases, release-notes.sh.
Proven locally: reproducible packages (two runs, different binary path and mtime, 2 s apart: identical bytes, both arches); apt install, alz --version, apt remove on Ubuntu 24.04 (arm64 native, amd64 emulated); dnf install and remove on Fedora 45 (same); mise locked install path of nfpm in a Linux container; workflows:lint; alz:check.
Only a GitHub run proves: AC1 (assets on a real release, SHA256SUMS, attestation), AC2 and AC3 (the jobs on the real runners; apt on a runner image without dpkg excludes), the matrix on ubuntu-24.04-arm.
<!-- SECTION:NOTES:END -->
