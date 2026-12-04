---
id: TASK-23
title: Decide on Windows support
status: Done
assignee:
  - '@architect'
created_date: '2026-11-19T17:14:00Z'
updated_date: '2026-12-04T13:22:00Z'
labels:
  - area:spec
milestone: m-9
dependencies: []
priority: high
ordinal: 350
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Paths, symlinks and hook commands differ on Windows, and nothing is tested there today.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 Either CI runs the suite on Windows and it passes, or the README states Windows is unsupported and why
- [x] #2 The decision is recorded with backlog decision create
- [x] #3 The decision names the Windows install channel (for example a Scoop bucket updated by the release workflow, winget, or Chocolatey) and why
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Outcome of this task
decision-46 (proposed) records the phases and the install channels. TASK-23 closes with phase 0. The native port (phases 1 to 3) gets its own tasks, filed only after the owner accepts decision-46. The evidence is in the notes of 2026-11-30, batches 1 and 2.

### Steps left in TASK-23, after the owner answers
1. The owner accepts or amends decision-46. Its status is changed by the CLI only (`backlog decision edit`). The answers to the questions in the comment are folded into its body before acceptance.
2. AC #1, README branch (docs-writer). The Install section of README.md states that `alz` is for macOS and Linux, that native Windows is not supported yet and why (the file-system and process safety layer is Unix-only today, see decision-46), and the interim path: the Linux release binary inside WSL2, with the clone in the WSL file system. It also says that teammates who only run Claude Code in a repository built by alz need no alz. Check: read the README and confirm that every command it names exists today (docs rule).
3. The teammate guide (TASK-151.4) links that README paragraph for the maintainer case. TASK-151.4 owns its own text.
4. AC #2: decision-46 exists (`backlog decision list --plain`). AC #3 (main-checkout copy of the task): decision-46 names Scoop first, mise second, and why.

### Spec
- Phase 0: no spec change. The spec states no platform list. The README carries the support statement.
- Later phases change the spec, each in its own task: the name rule for SafeRelPath (phase 1, section 5.3 "File names"); reparse points as links, the Windows cache and state locations, and the owner check on Windows (phase 2, sections 4.3, 6 and 7.13); none for phase 3.

### User-facing and version
- Phase 0 changes only the README: no version bump.
- Phase 1's name rule changes the layer format: a layer that holds such a name is refused. It needs a CHANGELOG entry and a minor bump (0.x).
- Phase 2 adds behaviour on a new platform, and phase 3 adds new archives and a channel: CHANGELOG entries in the release that ships them.

### Untrusted inputs these phases handle
- Names in layers, `layer.yaml`, `layer.lock` and remote layers. On Windows a name can alias another file (a trailing dot or space, 8.3 short names, case) or reach a device or a stream (CON, ':'). Phase 1 refuses these in the pure core before any file system call.
- Reparse points planted in the repository, in a layer or in the cache: junctions need no privilege on Windows. Phase 2 treats every reparse point as a link.
- Environment values on Windows (USERPROFILE, LOCALAPPDATA, HOME as Git Bash sets it). The spike decides which ones count. They are validated as AbsolutePath.
- Release assets read by the Scoop bucket workflow: verified by attestation and SHA256SUMS before a manifest names them.

### Subtasks proposed (not filed; after the owner accepts decision-46)
Phase 1, groundwork:
- W1. CI: cross-check the pure crates for x86_64-pc-windows-msvc on ubuntu (rust.yml job, the target added in the job as decision-42 does). Implementer. About 0.5 day.
- W2. Spec and alz-core: SafeRelPath refuses ':', the reserved device names with any extension, and a trailing dot or space, on every platform. Spec section 5.3, CHANGELOG, a minor bump. Tests: a property test that no accepted name aliases on Windows, plus a command test with a layer that holds CON.txt. Architect plans it, implementer builds it. 1 to 2 days.
- W3. alz-io: put the rustix and Unix-std calls behind one internal primitives seam (unix implementation only), byte-identical output, all tests unchanged. Rust plan from doc-6: name the primitives and the capability each needs. 3 to 4 days, possibly split into fs, git runner and terminal.

Phase 2, native port:
- W4. Spike (windows-latest, time-boxed to 2 days): verify the held-chain properties, junction detection with FILE_FLAG_OPEN_REPARSE_POINT, rename against held or open targets, OneDrive placeholders, CREATE_NO_WINDOW with GIT_TERMINAL_PROMPT=0 and GCM_INTERACTIVE=never, and how the env looks under Git Bash and PowerShell. Record the facts. The result is a decision on the walk (safe std or the cap-primitives fallback), the owner check (a vetted crate or a spec rule) and process-tree control.
- W5. Spec: Windows locations for the cache and state folders, reparse points as links, the owner check on Windows, and what `alz account allow` does there.
- W6. alz-core: an absolute-path model for drive-letter and UNC paths, and account-folder comparison on Windows (case-insensitive, `\\?\` stripped). Pure, with property tests.
- W7. alz-io Windows primitives for read, walk and scan (ReadOnlyDir, Dir, scan).
- W8. alz-io Windows primitives for writes (RepoRoot write, create, adopt, clear; temp file and rename with a bounded retry).
- W9. alz-io Windows CacheDir and StateDir, with the owner check chosen in W4.
- W10. The git runner on Windows: no console window, no prompt, and the process tree ended.
- W11. Make the integration and command tests portable (21 files use Unix APIs; the pty driver stays Unix-only, and its Windows twin or a skip is decided in W4).
Estimate for phase 2: 20 to 30 days.

Phase 3, CI, release and channel:
- W12. rust.yml: a windows-2025 job with the pinned mise Windows hash, `mise run rust:check`, as a required check. 2 to 5 days, including fixes.
- W13. release.yml: x86_64-pc-windows-msvc on windows-2025 and aarch64-pc-windows-msvc on windows-11-arm, .zip packaging, static CRT, archive count 6, `--version` check. Amend decision-25. 1 to 2 days.
- W14. The Scoop bucket repository (owner creates it) and its self-updating workflow, verifying attestations (mirror of TASK-55.8.3). 1 to 2 days.
- W15. README install for Windows (Scoop, mise), replacing the phase 0 paragraph. About 0.5 day.
- Optional, owner choice: Authenticode signing (W16). winget later (W17, needs a bot account and a decision).

### Checks that prove each phase
- Phase 0: the README text, read against the CLI.
- Phase 1: `mise run rust:check`; the new CI job green; `cargo check --target x86_64-pc-windows-msvc` for the pure crates.
- Phase 2: the same capability tests passing on windows-2025, plus the Windows-only link tests (junction, symlink, held-chain race).
- Phase 3: a tag run publishes six archives with verified attestations; `scoop install` and `mise use` run `alz --version` on a Windows runner.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30: the team pilot (TASK-151) is mostly on Windows, so this decision moves up. Teammates do not need alz for the pilot, because the generated files are committed. Only a maintainer who edits layers runs it, and until a native build exists that person can use WSL2. Scope of a native port: crates/alz-io builds every file and git effect on rustix (openat-style directory handles, O_NOFOLLOW, Unix modes) in about 30 files, and nothing is cfg(windows). The release workflow builds only darwin and linux-musl targets. Channel options: a Scoop bucket mirrors the Homebrew tap (owned by us, updated by the release workflow, no admin rights). winget is preinstalled on Windows 10 and 11 but every version is a pull request to a moderated repository. The Chocolatey community feed is moderated and usually needs admin rights.

2026-11-30 (@architect), batch 1: the size of a native port.

Board state: the 2026-11-30 edits to this task (AC #3, milestone m-9, priority high, the note on the team pilot) and TASK-151 to TASK-151.4 and milestone m-9 exist only as uncommitted files in the main checkout. This worktree branch does not have them; the plan below covers AC #3 as written there.

Compile check (pinned 1.100.0, target x86_64-pc-windows-msvc added to that toolchain with rustup, scratch target dir):
- `cargo check --locked --target x86_64-pc-windows-msvc -p alz-core -p alz-adapter -p alz-target-claude`: passes (exit 0). The pure crates and their dependencies (serde-saphyr, serde_json, regex-lite, sha1, sha2, unicode-normalization, thiserror) build for Windows.
- `cargo check` of alz-io for the same target: fails with 57 errors in the first pass, all unresolved imports (39 E0432, 18 E0433): `rustix::fs`, `rustix::process`, `rustix::termios`, `std::os::fd` and `std::os::unix` do not exist on Windows. Type errors would follow once the imports resolve, so 57 is a floor, not a size.
- Files: 25 of alz-io's source files call rustix. 45 files across the workspace use `std::os::unix` or `std::os::fd`; 21 of them are tests (10 alz-io integration tests, 2 alz command tests, test-support with its pty driver), and 1 is a unit test in alz-core.

Building the pure crates is not the same as being right on Windows. alz-core's path model is Unix-shaped: `AbsolutePath` starts with '/', walk names split on '/', and `HOME` is the home folder. `SafeRelPath` rejects backslash, NUL, and `.git` with a trailing dot or space. It does not reject ':' (alternate data streams, drive letters), the reserved device names (CON, NUL, AUX, PRN, COM1-9, LPT1-9, with any extension), or other names ending in a dot or space, which Win32 aliases. These are pure changes, but a name rule that rejects them on every platform changes the layer format (user-facing, a version bump).

Primitives alz-io relies on, and their Windows status:
- openat-style access relative to a directory handle: no safe std API on Windows. The native relative open is NtCreateFile with a RootDirectory handle, reachable only through FFI (unsafe).
- O_NOFOLLOW: Windows has FILE_FLAG_OPEN_REPARSE_POINT, which safe std exposes through `OpenOptionsExt::custom_flags`. A reparse point covers symlinks, junctions (any user can make one, no privilege needed), WSL links, OneDrive cloud placeholders and app execution aliases. "Refuse every link" therefore has to say what it does with cloud placeholders.
- fstat on the handle: `File::metadata` on an open handle (GetFileInformationByHandle) gives the type and the attributes, reparse included, in safe std. There is no owner and no mode.
- Modes 0700 and 0600, owner == euid, no group or world write: Windows has owners and ACLs, not mode bits. Reading an owner SID or a DACL, or creating with an explicit private ACL, needs FFI (unsafe). Nothing in safe std does it.
- geteuid: no equivalent. The current user is a SID from the process token (FFI).
- setsid and the process-group kill (git runner without a terminal): Windows has no controlling terminal and no process groups in that sense. The equivalents are creation flags (CREATE_NO_WINDOW, DETACHED_PROCESS; safe through `CommandExt::creation_flags`) and a Job Object to end git and its children (FFI).
- termios for the `alz account allow` prompt: the console API (SetConsoleMode without ENABLE_PROCESSED_INPUT, so Ctrl-C arrives as input), FFI.
- O_CREAT|O_EXCL lock and temporary files: `OpenOptions::create_new`, safe. Replace by rename: `std::fs::rename` (MoveFileEx with replace), safe. It fails with a sharing violation while another process (an editor, the indexer, antivirus) holds the target without FILE_SHARE_DELETE, so writes need a bounded retry.
- The execute bit that the pinned-tree scan reads: Windows has none, and Git for Windows sets core.fileMode=false.

The workspace forbids `unsafe_code` in every alz crate, and the Rust rule says no unsafe. Calling windows-sys from alz-io therefore breaks that rule unless the owner makes an exception. The unsafe code has to stay inside a dependency, as rustix's does today (decision-27).

2026-11-30 (@architect), batch 2: alternatives, CI and release, install channels. Levels: SOURCE (read in the source at the named version), DOCS (vendor page), UNVERIFIED.

Alternatives for the file system on Windows:
- cap-std / cap-fs-ext 4.0.3 (2026-08-20, licence "Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT", which passes deny.toml through MIT). SOURCE, cap-primitives 4.0.3:
  - Opens a name relative to a directory handle with NtCreateFile and RootDirectory (`windows/fs/create_file_at_w.rs`, an `#![allow(unsafe_code)]` module). That is a real openat.
  - create_dir, rename, remove_file, remove_dir, read_dir, symlink and hard_link are path based: they take the handle's path with GetFinalPathNameByHandle and join the name (`windows/fs/get_path.rs`, `concatenate`).
  - It makes that safe by opening every directory without FILE_SHARE_DELETE, "so that directories can't be renamed or deleted underneath us, since we use paths to implement many directory operations" (`windows/fs/dir_utils.rs`).
  - It refuses the reserved device names on open (`windows/fs/open_impl.rs`).
  - On Windows it depends on windows-sys and winx; on Unix it depends on rustix with `fs`, `process`, `termios` and `time`.
  - decision-27 rejected it for Unix: a user-space sandbox, links inside the sandbox followed by default, RUSTSEC-2026-0482, and a change of maintainer home. Taking it for Windows only would be a new dependency decision. It gives no owner or ACL check.
- windows-sys called from alz-io: everything is reachable, but every call is unsafe. That contradicts `unsafe_code = "forbid"` and the Rust rule, so only an owner exception, confined to one module, would allow it. Not recommended.
- An alz-owned walk on safe std (`std::os::windows::fs::OpenOptionsExt`: `custom_flags`, `share_mode`, `access_mode`; `File::metadata` on the handle; `MetadataExt::file_attributes`): open each component by its full verbatim path with FILE_FLAG_OPEN_REPARSE_POINT and FILE_FLAG_BACKUP_SEMANTICS and without FILE_SHARE_DELETE. Check on the handle that the result is not a reparse point and has the expected type, and keep every handle of the chain open while working below it. This is cap-std's own premise for its path-based operations, without its dependencies and without unsafe in alz. UNVERIFIED until a spike on a windows runner shows: a held directory cannot be renamed or deleted by another process; a junction opened with FILE_FLAG_OPEN_REPARSE_POINT is seen as a reparse point; a non-empty held directory cannot be turned into a junction; how std::fs::rename behaves against a held or open target. If the spike fails, cap-primitives for Windows only is the fallback, by a new decision.
- WSL2 only: no code. The Linux musl binary runs unchanged. Keep the clone in the WSL file system, not under /mnt/c: DrvFs reports other owners and modes, and the cache and state checks were written for a native Linux file system (UNVERIFIED on DrvFs, so the guide says "inside WSL").

Which invariants are hard on Windows, and how:
- No link is followed. Windows has more kinds of reparse point than Unix has links: symlinks (need Developer Mode or a privilege), junctions (any user can make one), WSL links, OneDrive placeholders and app execution aliases. FILE_FLAG_OPEN_REPARSE_POINT plus an attribute check on the handle refuses all of them. That also refuses a repository kept in a OneDrive folder with Files On-Demand (UNVERIFIED whether hydrated files keep their reparse tag), so the spec has to say so. Names alias in ways a byte compare misses: a trailing dot or space is dropped, 8.3 short names (PROGRA~1), ':' streams, device names, and case folding (as on APFS today).
- Writes only below the repository root. There is no safe openat, so each write is path based under a chain of held handles. The repository root comes from the account-folder walk, which must also handle drive letters, UNC paths and `\\?\` prefixes (AbsolutePath starts with '/' today).
- State-directory and cache checks (owner == effective user, no group or world write, folders made with 0700, files with 0600). Windows has owner SIDs and DACLs, not modes or uids. Safe std cannot read or set them. The spec already says what happens without them: "A platform where the user id cannot be read ... means the file is ignored", and the account-file reason "the owner of the file cannot be checked on this platform". So allowed.yaml and accounts.yaml would fail closed on Windows, which is safe.
- The cache root has the same owner and mode rule (spec section 7, "Each missing folder of the cache root is created with mode 0700 ... A cache root that the effective user does not own ... is refused"). Failing closed there means no remote layer at all (github:, git:). A native port therefore needs an ACL check (a vetted crate whose unsafe code stays inside it, or an owner exception) or a spec rule for Windows. That is the main owner question for the port.
- The git runner without a terminal (setsid, process group, `/dev/tty`). Windows has none of these. Use CREATE_NO_WINDOW (safe), GIT_TERMINAL_PROMPT=0 and GCM_INTERACTIVE=never in the explicit child environment. Ending git's children (ssh) needs a Job Object (FFI); without one, only git is ended. UNVERIFIED how Git Credential Manager behaves without a console.
- The `alz account allow` prompt (termios, same-device check, type-ahead discard, Ctrl-C as an answer). `std::io::IsTerminal` is safe on Windows. The rest needs the console API (FFI). It either waits for the ACL work or the command refuses on Windows.

CI and release (rust.yml and release.yml read at HEAD 43558aa):
- rust.yml runs `mise run rust:check` and `rust:doc` on ubuntu-latest and macos-latest through jdx/mise-action. The mise binary is pinned by version and sha256 per platform (PINNED_MISE_SHA256_LINUX_X64, ..._MACOS_ARM64), so a Windows job needs a Windows x64 hash of the pinned mise 2026.9.1. The mise.toml tasks are one-liners with `&&`, which cmd also runs. rust:deny and rust:audit use sh syntax, but they run on Linux only.
- A cheap guard now: a job that runs `cargo check --locked --target x86_64-pc-windows-msvc -p alz-core -p alz-adapter -p alz-target-claude` on ubuntu, so the pure crates keep building for Windows. A real windows-latest test job only makes sense after the alz-io port. Until then it fails at compile time.
- release.yml: a matrix of four targets on named runners. Its `release` job hard-codes "expected 4 archives", and package.sh makes .tar.gz. Windows needs: a matrix entry `x86_64-pc-windows-msvc` on `windows-2025` (named, not -latest, per decision-42), `.exe`, a `.zip` archive, `--version` run natively, and the count raised. GitHub docs (DOCS): windows-2025 and windows-11-arm are standard runners, free for public repositories, and windows-11-arm is generally available since 2025-08. `aarch64-pc-windows-msvc` on `windows-11-arm` costs one more matrix entry. MSVC links the CRT dynamically by default (vcruntime140.dll). For one self-contained exe, `-C target-feature=+crt-static` in the dist build for Windows (UNVERIFIED on the pinned toolchain).
- Signing: the existing build attestation (Sigstore, actions/attest-build-provenance) covers a .zip like any other file, and `gh attestation verify` works on Windows. Windows' own trust (SmartScreen, Smart App Control) looks at Authenticode, which needs a paid certificate service such as Azure Artifact Signing, or an open-source programme such as SignPath Foundation. Either is an owner decision with cost or terms (prices UNVERIFIED). Scoop and mise download without the browser's mark of the web, so SmartScreen's download prompt does not apply to them (UNVERIFIED). Smart App Control may still block an unsigned exe on machines that have it on (UNVERIFIED).

Install channels:
- Scoop bucket: DOCS (Scoop README): installs into the user's folder from a regular, non-admin PowerShell, with no UAC prompt; `scoop bucket add <name> <url>`; manifests are JSON with `hash`, `checkver` and `autoupdate`. SOURCE (lib/decompress.ps1, master): .zip is expanded natively, and tar formats go through 7-Zip, so the Windows archive should be a .zip. A bucket repository can update itself like the Homebrew tap (decision-41): a scheduled or manual workflow in the bucket reads the release, runs `gh attestation verify` on the .zip, checks SHA256SUMS, writes the manifest and commits with its own token. No credential in agent-layerz, and the owner controls it.
- winget (microsoft/winget-pkgs): preinstalled on Windows 10 and 11, and portable zips are supported. But every version is a moderated pull request, and the automation tools (Komac, WinGet Releaser) need a classic token with `public_repo` (DOCS: Komac README; fine-grained tokens cannot open the pull request). That token can write to every public repository of its owner, and it would sit in CI. That runs against decision-41 and decision-4's "no stored credential". Defer, and use a dedicated bot account if it is ever chosen.
- Chocolatey community feed: moderated, needs an API key, and installs usually need admin rights. Not suited.
- mise github backend: SOURCE (src/backend/asset_matcher.rs at v2026.9.1): "windows" in `x86_64-pc-windows-msvc` matches the Windows pattern, `msvc` is a known libc, aarch64 and x86_64 are known, and on Windows a .zip scores above every tar format. So `alz-<version>-x86_64-pc-windows-msvc.zip` is picked with no config. DOCS (mise github backend page): on public GitHub it checks the release's artifact attestations. It is the same command on every OS, and nothing extra to run.
- cargo-binstall (TASK-148) and the mise registry (TASK-149) follow from the same asset names. `cargo install` builds from source and needs the MSVC build tools, too heavy for teammates.
Recommendation: Scoop bucket first, the mise github backend second. winget is deferred, Chocolatey is not used.

2026-11-30 (@architect), wrap-up.
- Recorded decision-46 (status proposed) with `backlog decision create ... -s proposed`. Context, Decision and Consequences were filled by hand under the standing exception. Wrote the plan. The task is labelled needs:owner-approval, and the comment holds owner questions Q1 to Q6.
- Context the coordinator relayed from the owner on 2026-11-30: there is no company package manager, and in week 1 only the owner edits layers, on macOS. So the native port is off the pilot's critical path, and WSL2 is a fallback for a later Windows maintainer, not a week-1 need. With no company channel to fit, the choice is among public channels, which supports a self-updating Scoop bucket as primary.
- Correction to batch 2: the "no stored credential" rule for winget is the release workflow's own ("no long-lived token or secret exists", release.yml header) and decision-41's. decision-4 is about npm trusted publishing.
- AC #2 evidence: `backlog decision create` printed "Created decision decision-46"; the file is in backlog/decisions/ as decision-46.
- The x86_64-pc-windows-msvc rust-std is now installed in the pinned 1.100.0 toolchain (rustup target add, outside the repository). Remove it with `rustup target remove --toolchain 1.100.0-aarch64-apple-darwin x86_64-pc-windows-msvc` if unwanted.
- Not committed, as the coordinator asked.

2026-11-30: AC #3 is met by decision-46 (accepted, merged in #66): Scoop first, mise second, winget later, no Chocolatey. AC #1 (the README paragraph) is still open, for the docs-writer.

2026-12-04: AC #1, README branch. The Limits today paragraph now says native Windows is unsupported and why (the safe file and git layer in alz-io is built on Unix-only calls), the WSL2 interim with the clone in the WSL file system, and points to decision-46 and TASK-175. It names no command. Phases 1 to 3 are filed as TASK-175 with subtasks 175.1 to 175.15, as the plan said to do after the owner accepted decision-46. Not filed: Authenticode signing (owner: not now) and winget (needs a bot account and a decision); both are noted in TASK-175's description.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-11-30T09:58:00Z

---

Owner approval needed: decision-46 (proposed). Blocked until it is answered: the README paragraph (AC #1) and filing the phase 1 to 3 subtasks listed in the plan.

Q1. Support path. (a) WSL2 now, a native port in three phases [recommended]; (b) WSL2 only, Windows unsupported for good; (c) start the native port now and skip the WSL2 interim. Recommendation (a): the pilot does not wait for the port, because teammates need no alz.

Q2. Primary Windows channel. (a) a Scoop bucket in your account that updates itself like the tap, so no credential exists [recommended]; (b) winget, which needs a classic public_repo token in CI or a bot account, and a moderated pull request per version; (c) mise only. Secondary: the mise github backend. Do you approve creating a bucket repository (for example gautamr/scoop-bucket) when phase 3 starts?

Q3. Phase 1 name rule. Refuse ':', the reserved device names and a trailing dot or space in layer file names on every platform (a layer-format change, minor bump) [recommended], or only when alz runs on Windows (a layer valid on macOS could then fail on Windows).

Q4. The owner check on Windows (cache root, allowed.yaml). The spike decides between (a) a vetted crate that reads owner SIDs and DACLs, with the unsafe code inside it [recommended if a maintained one passes intake], (b) a spec rule that trusts the folder's place under the user profile, or (c) an exception to "no unsafe" for one alz-io module [not recommended]. Is (c) off the table?

Q5. Authenticode signing of alz.exe (Azure Artifact Signing at a monthly cost, or the SignPath Foundation programme for open source). Not now [recommended]; revisit if Smart App Control or SmartScreen blocks a pilot teammate.

Q6. aarch64 Windows (windows-11-arm) in the first Windows release, or x86_64 only? Recommendation: both, because it costs one matrix entry.

* * *

---

author: @owner
created: 2026-11-30T10:22:00Z

---

Owner accepted the proposed decision on 2026-11-30 ("yes to all"), including every recommended default for the open questions.

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
decision-46 (accepted) settles Windows support: WSL2 now, a native port with no unsafe code in alz later, shipped as .zip through a self-updating Scoop bucket and then mise. The README states the gap and why. The native port and install are filed as TASK-175 (15 subtasks across the three phases). Follow-up: TASK-175.1 and TASK-175.3 have no dependencies and can start.
<!-- SECTION:FINAL_SUMMARY:END -->
