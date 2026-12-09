---
id: TASK-179
title: >-
  Release: .deb and .rpm packages for Linux x86_64 and arm64, with sums,
  attestation and an install check
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2026-12-09T04:08:00Z'
updated_date: '2026-12-09T05:25:00Z'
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
- [x] #2 CI installs the .deb on Ubuntu with apt and the .rpm on a Fedora container, runs alz --version and checks the version, and removes the package cleanly
- [x] #3 The release dry run on main builds and checks the packages without publishing anything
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

Security-review follow-up (2026-12-09), same branch:
- Packaging moved out of the build job into a `packages` job (needs build; matrix over the two Linux targets on their native runners, read-only token). It downloads only that target's archive artifact, checks it against its .sha256, extracts alz, packages with nfpm, proves both packages hold the archive's alz byte for byte (scripts/release/compare-package-binary.sh: dpkg-deb -x, rpm2cpio | cpio), repeats the build and cmp's, runs the apt check and the Fedora dnf check, and uploads only the packages and their .sha256 as alz-packages-<target>. The build job no longer installs or runs nfpm or uses root. The release job needs the new job and downloads both artifact sets.
- Release job: scripts/release/release-files.sh names the 8 files; check, attest-verify and `gh release create` use those exact names (exact loop comparison, dotfiles included), not globs.
- check-package.sh: offline install (apt --no-install-recommends; dnf --setopt=install_weak_deps=False --disablerepo='*'); exact mode/owner/path of every entry (deb via dpkg-deb -c, rpm via a FILEMODES/FILEUSERNAME queryformat); rpm --scripts, --triggers and --filetriggers must be empty (Fedora 45's rpm supports --filetriggers).
- README and release-notes.sh: verify with sha256sum and `gh attestation verify --repo --signer-workflow --source-ref refs/tags/v<version>`, placed above the install commands, with a package example.
- mise.toml and mise.lock added to the pull_request paths.
Ran locally: scripts in Ubuntu 24.04 and Fedora 45 containers for arm64 (native) and amd64 (emulated) including the archive sum check, extraction, reproducibility repeat and cmp against the archive; negative cmp; the release job's check step (extracted, run under bash 5) with stray, hidden, near-miss and missing files; shellcheck; mise run workflows:lint; mise run alz:check. Only a GitHub run proves the packages job on the real runners (mise-action with install_args for nfpm, rpm2cpio/cpio availability, docker on the arm runner) and the release job.

Second review follow-up (2026-12-09): the packages job now uploads only its four files by explicit path. The release job downloads without merge-multiple (one folder per artifact) and scripts/release/collect-release-files.sh copies into dist only each artifact's own files (alz-<target>: its archive and sum; alz-packages-<target>: its .deb, .rpm and sums), failing on any other entry, a non-regular file, a missing file, an unexpected artifact or a name collision. The release job repeats the package-versus-archive binary comparison before attesting, installing nothing (dpkg-deb for the .deb; rpm2cpio with cpio or bsdtar for the .rpm, and a warning if the runner has neither). Residual risk recorded in decision-54: code in the packages job could in principle replace the alz-<target> artifact with the artifact token; archive sums as build-job outputs are awkward with a matrix, so not done. Tested locally: collect script with happy path, a packages artifact holding an archive-named file, a stray file, a hidden file, a nested folder, a symlink, a missing file, an extra and a missing artifact, a non-empty dist and a bad version; the comparison step in Ubuntu with no rpm tool (warning), with bsdtar and with rpm2cpio; shellcheck; workflows:lint; alz:check. Only CI proves the artifact folder layout of download-artifact without merge-multiple and multi-path upload-artifact.

2026-12-09: PR #120 CI at 59f773a: packages jobs on ubuntu-24.04 and ubuntu-24.04-arm passed every step (archive sum, reproducible packaging, binary cmp against the archive, apt install/remove, dnf install/remove in the pinned Fedora container, upload of the four files). AC1 (assets on a real release, in SHA256SUMS and attested) and the release job's collect and compare steps are proven only by the next tagged release. Security review: no blockers; findings 1-7 and the artifact-merge gap fixed; residual risk recorded in decision-54.
<!-- SECTION:NOTES:END -->
