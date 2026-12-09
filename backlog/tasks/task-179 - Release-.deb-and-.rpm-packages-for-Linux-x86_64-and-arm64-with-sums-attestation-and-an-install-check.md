---
id: TASK-179
title: >-
  Release: .deb and .rpm packages for Linux x86_64 and arm64, with sums,
  attestation and an install check
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2026-12-09T04:08:00Z'
updated_date: '2026-12-09T04:08:00Z'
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
- [ ] #4 Packages are reproducible: the same commit and SOURCE_DATE_EPOCH give byte-identical files
- [ ] #5 README Install has a Debian/Ubuntu and a Fedora/RHEL row; the Features table marks the packages
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
decision-54 (proposed): nfpm, four packages, no repository yet.
<!-- SECTION:NOTES:END -->
