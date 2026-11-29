---
id: doc-8
title: 'Release plan: 0.2.0 and the install channels'
type: specification
created_date: '2026-11-29T13:06:00Z'
updated_date: '2026-11-29T13:06:00Z'
tags:
  - plan
  - release
---
# Release plan: 0.2.0 and the install channels

The first Rust release, and every way a user gets it. Owner decisions: the version is 0.2.0
(2026-11-28), a release candidate v0.2.0-rc.1 proves the pipeline first (2026-11-29), the
Homebrew tap pulls releases with no credential (decision-41). Releases are published only by
CI (decision-4); the owner's gates are the v* tag ruleset and the release environment.

## Channels

| Channel | User runs | Fed by | When | Task |
| --- | --- | --- | --- | --- |
| GitHub release | download the archive | `.github/workflows/release.yml` on a `v*` tag | rc.1 | TASK-55.8.2 |
| mise, github backend | `mise use -g github:gautamr/agent-layerz` | reads the GitHub release directly | rc.1, checked on it | TASK-55.8.4 |
| Homebrew tap | `brew install gautamr/tap/alz` | a workflow in `gautamr/homebrew-tap` verifies attestations and writes the formula | before 0.2.0 | TASK-55.8.3 |
| From source | `mise run install:local` in a clone | the repository | today | done |
| cargo from git | `cargo install --locked --git https://github.com/gautamr/agent-layerz --tag v<version> alz` | the repository at a tag | after rc.1 | TASK-146 |
| crates.io | `cargo install --locked alz` | a CI publish job, if the owner chooses it | after 0.2.0 | TASK-147 |
| cargo-binstall | `cargo binstall alz` | binstall metadata pointing at the release archives | after crates.io | TASK-148 |
| mise registry | `mise use -g alz` | a registry entry in the mise project | after 0.2.0 | TASK-149 |

homebrew-core is out of scope until alz meets its notability rules.

## Release notes

CHANGELOG.md (Keep a Changelog) is the one place changes are written. Its sections open with a
short summary and keep Security first. The release workflow publishes the version's section,
or for a release candidate the Unreleased section, followed by install and verify instructions
(`scripts/release/release-notes.sh`). There is no separate notes file.

## Steps

1. Merge the release-preparation pull request: `crates/alz` at 0.2.0-rc.1, the CHANGELOG
   summary and Security section (owner approves the wording), the notes footer.
2. Create the tag `v0.2.0-rc.1` on GitHub and approve the run in the release environment.
3. Check the pre-release: four archives, SHA256SUMS, `gh attestation verify` for each, and
   `mise use -g github:gautamr/agent-layerz@0.2.0-rc.1` then `alz --version` on macOS arm64 and
   Linux x86_64. Check `cargo install --git` (TASK-146).
4. Write the tap workflow and formula (TASK-55.8.3) and prove `brew install` on the pre-release.
5. Release 0.2.0: rename the Unreleased section to `[0.2.0]` with the date, set `crates/alz` to
   0.2.0, tag `v0.2.0`. README: drop the 🔜 markers of Homebrew and mise, set the Install row to ✅.
6. Commit and close the private security tasks now that the release discloses them, and
   publish GitHub security advisories if the owner wants them.
7. Later: crates.io (TASK-147), cargo-binstall (TASK-148), the mise registry (TASK-149).
