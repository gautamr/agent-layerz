---
id: decision-54
title: >-
  Linux .deb and .rpm packages built with nfpm from the release binary; no APT
  repository yet (TASK-179)
date: '2026-12-09T04:08:00Z'
status: accepted
---
## Context

Linux users install alz with mise, cargo or the release archive. A Linux developer joining the
team pilot asked for `apt`. The owner weighed three options on 2026-12-09: a `.deb` file attached
to each GitHub release, our own signed APT repository, or the Debian and Ubuntu archives. The
owner chose the first. An APT repository needs a GPG key held by CI; that key would be a new trust
root for every machine that adds it, so it waits until people ask for automatic updates.

The release binaries are static musl builds (decision-25), so one package per architecture runs on
every Debian, Ubuntu, Fedora and RHEL release without dependencies. Releases are built natively on
named runners and never cross-compiled (decision-42), and every published file is listed in
SHA256SUMS and covered by a build attestation.

Two tools can package a prebuilt binary:

- **nfpm** (from the GoReleaser project): one static binary and one YAML file that produce `.deb`
  and `.rpm` (and apk, Arch) from files already built. It is in the aqua registry, so mise pins it
  by version and checks its checksum, the way the repository pins cargo-deny and actionlint. It
  honours `SOURCE_DATE_EPOCH`, so packages can be byte-identical.
- **cargo-deb** plus **cargo-generate-rpm**: Rust tools configured in `Cargo.toml`. Two tools for
  two formats, each installed by compiling from crates.io (slower, and more code in the release
  job's supply chain), and package metadata mixed into the crate manifest.

## Decision

1. Each release attaches `alz_<version>_amd64.deb`, `alz_<version>_arm64.deb`,
   `alz-<version>-1.x86_64.rpm` and `alz-<version>-1.aarch64.rpm`.
2. The packages are built with **nfpm**, pinned through mise (aqua backend) like the other release
   tools, from one config in the repository. They wrap the exact binary the native Linux build job
   produced for the archive of the same architecture; nothing is rebuilt or cross-compiled.
3. A package installs `/usr/bin/alz`, the licence and README under `/usr/share/doc/alz/`, and
   declares no dependencies (the binary is static) and git as a recommendation. It runs no
   install scripts.
4. The packages are listed in SHA256SUMS and covered by the same build attestation as the archives.
5. Before publishing, CI installs the `.deb` with `apt` on Ubuntu and the `.rpm` with `dnf` in a
   Fedora container, checks `alz --version` against the tag, and removes the package. The release
   dry run on main does the same without publishing.
6. Packages are reproducible: `SOURCE_DATE_EPOCH` is the tagged commit's time.
7. No APT or RPM repository and no package-signing key for now. Users verify a package with
   `sha256sum -c` or `gh attestation verify`. A signed repository needs its own decision.

## Consequences

- Debian and Ubuntu users run `sudo apt install ./alz_<version>_amd64.deb`; Fedora and RHEL users
  run `sudo dnf install ./alz-<version>-1.x86_64.rpm`. `apt upgrade` and `dnf upgrade` do not see
  new versions: users download the next package, or use mise for updates.
- The release job gains one pinned tool (nfpm) and four files per release. No new Rust dependency,
  no new secret.
- A package installed with apt and a binary installed with mise or `install:local` can both be on
  PATH; the README says which one wins and how to remove the package (`sudo apt remove alz`).
- Adding an APT repository later reuses these packages: only the signed index and its hosting are new.
- Accepted residual risk: the packages job downloads the `alz-<target>` archive artifact with the
  runner's artifact token, so code running there (a malicious pinned nfpm, or the install checks)
  could in principle use that token to replace the artifact. The release job closes most of the
  ways this could matter: it takes from each artifact only the files that artifact is for
  (`collect-release-files.sh`), checks the exact set of names and sums, and compares the binary
  inside every package with the one in its archive. It cannot tell a replaced archive from a
  genuine one, because both sums travel with the archive. Closing that would need each archive's
  SHA-256 handed from the build job to the release job as a job output; a matrix job has one output
  per job rather than one per target, so that is awkward and is not done. The risk is accepted
  because it needs a malicious nfpm (pinned by checksum and cosign-verified at lock time) and abuse
  of the artifact service, and a release is approved by the owner.
