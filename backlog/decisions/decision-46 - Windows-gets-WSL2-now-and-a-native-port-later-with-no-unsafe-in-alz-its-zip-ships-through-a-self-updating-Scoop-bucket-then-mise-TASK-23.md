---
id: decision-46
title: >-
  Windows gets WSL2 now and a native port later, with no unsafe in alz; its zip
  ships through a self-updating Scoop bucket, then mise (TASK-23)
date: '2026-11-30T09:57:00Z'
status: accepted
---

## Context

decision-25 left Windows undecided. The team pilot (TASK-151) is mostly on Windows. Teammates do
not run alz, because the generated files are committed. A maintainer on Windows does, and so does
a teammate who edits a layer. TASK-23's notes of 2026-11-30 hold the evidence. In short:

- **Compile check** (pinned 1.100.0, target `x86_64-pc-windows-msvc`):
  - `alz-core`, `alz-adapter` and `alz-target-claude` build.
  - `alz-io` fails with 57 unresolved imports in the first pass (`rustix::fs`, `rustix::process`,
    `rustix::termios`, `std::os::fd`, `std::os::unix`).
  - 25 alz-io source files call rustix, and 45 files across the workspace use Unix std APIs, 21 of
    them tests.
  - alz-core's path model is Unix-shaped: `AbsolutePath` starts with `/`, and `SafeRelPath` lets
    through `:`, device names and names ending in a dot or space.
- **What has no safe std equivalent on Windows:**
  - relative open from a directory handle (NtCreateFile with RootDirectory);
  - owner and DACL checks instead of uid and mode;
  - the current user's SID;
  - Job Objects instead of process groups;
  - the console API instead of termios.

  All of these are FFI, so unsafe. Every alz crate forbids `unsafe_code`, and decision-27 keeps
  unsafe code inside dependencies.
- **What safe std has on Windows:**
  - `OpenOptionsExt` (`custom_flags` with FILE_FLAG_OPEN_REPARSE_POINT and
    FILE_FLAG_BACKUP_SEMANTICS, `share_mode` without FILE_SHARE_DELETE);
  - `File::metadata` on a handle, with its attributes;
  - `create_new` and `rename`;
  - `IsTerminal`;
  - process creation flags.
- **cap-primitives 4.0.3 (read in its source):**
  - It opens relative to a handle with NtCreateFile.
  - Its directory operations (create, rename, remove, read_dir) are path based. They rely on every
    directory being opened without FILE_SHARE_DELETE, so that it "can't be renamed or deleted
    underneath us".
  - On Windows it brings windows-sys and winx.
  - decision-27 already turned it down for Unix.
- **The spec already fails closed where the owner cannot be checked.** allowed.yaml and
  accounts.yaml are ignored ("the owner of the file cannot be checked on this platform"). The cache
  root, however, must be owned by the user and not writable by group or others. Without a Windows
  check, no remote layer could be fetched.
- **Release today:**
  - four targets, archived as .tar.gz;
  - release.yml expects exactly four archives;
  - each archive gets a Sigstore build attestation, with no stored credential;
  - the Homebrew tap pulls and verifies the release itself (decision-41).
- **Channels:**
  - Scoop installs per user without admin rights and expands .zip natively.
  - winget needs a moderated pull request per version, and its automation (Komac, WinGet Releaser)
    needs a classic token with `public_repo` stored in CI.
  - Chocolatey is moderated, needs an API key and usually admin rights.
  - mise's github backend at the pinned 2026.9.1 picks `*-x86_64-pc-windows-msvc.zip` on Windows and
    checks GitHub attestations.

Options weighed:
1. Only state in the README that Windows is unsupported.
2. WSL2 for those who run alz.
3. A native port on cap-std for Windows.
4. A native port calling windows-sys from alz-io, which needs an exception to "no unsafe".
5. A native port on an alz-owned walk over safe std.

## Decision

**Phases.** Each later phase is its own set of tasks and pull requests.

0. **Now (pilot).**
   - Native Windows is not supported. The README says so and why.
   - Whoever runs alz on Windows uses the Linux release binary in WSL2, with the clone inside the
     WSL file system (not under `/mnt/c`).
   - Teammates need nothing.
   - A layer edit made without alz is caught by `alz check` in the pilot repositories' CI
     (TASK-151 AC #1), and the maintainer rebuilds.
1. **Groundwork, with no change in behaviour on macOS and Linux except the name rule.**
   - CI cross-checks the pure crates for `x86_64-pc-windows-msvc`.
   - `SafeRelPath` refuses, on every platform, names that Windows aliases or treats specially:
     `:`, the reserved device names with any extension, and a trailing dot or space. This is a
     layer-format change: the spec, a CHANGELOG entry and a minor version bump.
   - alz-io is split into its capability logic and a small internal seam of file-system and
     process primitives. Only the Unix seam is implemented, behind the same tests.
2. **The native alz-io port for Windows**, behind the same capability types and tests.
   - **No unsafe code in any alz crate.**
   - A spike on a Windows runner comes first. The walk stays alz's own, on safe std:
     - each component is opened by its full verbatim path with FILE_FLAG_OPEN_REPARSE_POINT and
       without FILE_SHARE_DELETE, and checked on its handle;
     - every handle of the chain is held while alz works below it;
     - every reparse point counts as a link.
   - If the spike shows that this cannot be made race-free, cap-primitives for Windows only is the
     fallback, by a new decision.
   - The cache-root owner check, the git process tree and the `alz account allow` prompt need FFI
     on Windows. The spike's decision chooses, for each, a vetted crate whose unsafe code stays
     inside it, or a spec rule for Windows. Until then, the account files fail closed as the spec
     says.
   - Windows locations for the cache and state folders go into the spec.
3. **CI and release.**
   - A Windows test job joins the required checks.
   - release.yml builds `x86_64-pc-windows-msvc` on `windows-2025` and `aarch64-pc-windows-msvc`
     on `windows-11-arm`, as .zip archives holding `alz.exe`, LICENSE and README.md, with the CRT
     linked statically. They get the same sums, attestation and `--version` check as the other
     archives.
   - decision-25's target list is amended then.

**Channels.**
- **Primary: a Scoop bucket in the owner's account that updates itself as the tap does
  (decision-41).** A scheduled or manual workflow in the bucket:
  - reads the latest release;
  - verifies each Windows zip with `gh attestation verify` against release.yml and checks it
    against SHA256SUMS;
  - writes the manifest and commits it with its own token.

  agent-layerz holds no credential to it. Users run `scoop bucket add` and `scoop install alz`,
  without admin rights.
- **Secondary: mise's github backend.** It is the same `mise use -g github:gautamr/agent-layerz`
  as on macOS and Linux, needs nothing new, and checks attestations itself. cargo-binstall
  (TASK-148) and the mise registry (TASK-149) follow from the same asset names.
- **winget is deferred.** It needs a classic `public_repo` token in CI, which can write to every
  public repository of its owner, and a moderated pull request per version. If chosen later, it
  needs a dedicated bot account and a new decision.
- **Chocolatey is not used.**

**Authenticode signing is not decided here.** It is an owner choice with cost or terms. Sigstore
attestations remain the provenance proof.

## Consequences

- **TASK-23.** AC #1 is met by the README branch in phase 0. The CI branch comes with phase 3.
  AC #3 is met by the channel choice above.
- **User-facing changes:**
  - phase 1's name rule (layer format: spec, CHANGELOG, minor bump);
  - phase 2's Windows locations, the reparse-point rule and the OneDrive note (spec, CHANGELOG);
  - phase 3's new archives (README install section, release notes).
- **Supply chain.** deny.toml checks all targets, so any Windows-only crate chosen in phase 2 is
  checked as well. Each such crate is its own dependency decision.
- **Risks:**
  - the spike may fail, which leads to the cap-primitives fallback;
  - a repository in a OneDrive folder may be refused as a link;
  - the MSVC CRT linking needs checking;
  - Smart App Control may block an unsigned exe on machines that have it on;
  - the suite has many command tests with Unix assumptions.
- **Estimate (implementer days, rough):**
  - phase 0: about 1;
  - phase 1: 4 to 6;
  - phase 2: 20 to 30, including the spike and making the tests portable;
  - phase 3: 5 to 9, including the Scoop bucket.
