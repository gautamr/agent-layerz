---
id: decision-42
title: >-
  Build the release binaries natively on named runners, linking musl statically
  with rustc's own libc and no cross or zig, in a dist profile, with the
  tag-version check and the release environment as gates (proposed, TASK-55.8.2)
date: '2026-11-28T17:24:00Z'
status: proposed
---
## Context

decision-25 fixed the four release targets and left open how to build musl and whether the
targets are supported; decision-39 made CI the only publisher. TASK-55.8.2 builds them in
`.github/workflows/release.yml`. Checked on 2026-11-28:

- Rust support tiers, from https://doc.rust-lang.org/rustc/platform-support.html (the page states no
  Rust version; the pin is 1.100.0):
  - `aarch64-apple-darwin`: tier 1 with host tools (macOS 11.0+).
  - `x86_64-apple-darwin`: tier 2 with host tools (macOS 10.12+). The page has no note about a
    planned demotion.
  - `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl`: tier 2 with host tools, musl
    1.2.5. Tier 2 targets are guaranteed to build and have the full standard library, but their
    tests are not run on every change.
- GitHub-hosted runners for a public repository are free, from
  https://docs.github.com/en/actions/reference/runners/github-hosted-runners: `macos-26` (macOS 26,
  arm64; `macos-latest` points to it), `ubuntu-24.04` (x64) and `ubuntu-24.04-arm` (arm64). Intel
  macOS images (`macos-15-intel`, `macos-26-intel`) also exist.
- `Cargo.lock` has one native dependency, the `libc` crate, which compiles no C code (no `cc` or
  `cmake` crate is in the graph), and `rustix` uses the Linux syscall interface directly.
- A musl target needs its `rust-std` on any host. rustc links musl statically by default and ships the
  musl C runtime inside that `rust-std`, so the host needs only a linker (`cc`).
- Locally verified on macOS arm64 with the pinned toolchain: both Apple targets build with the
  `dist` profile (`x86_64-apple-darwin` as a rustup cross target), `alz --version` runs
  natively and, for the Intel binary, under Rosetta, and the binaries require macOS 11.0 (arm64)
  and 10.12 (x86_64), not the runner's SDK.
- Adding `targets = ...` to the `rust` entry of `mise.toml` changes the options that `mise.lock`
  records for rust, so `MISE_LOCKED=1` fails ("rust@1.100.0 is not in the lockfile") until
  `mise lock` is run again, and that leaves the old entry beside the new one. Every job of
  rust.yml would also install the new targets.

Options for musl: `cross` (a container image with a musl toolchain per target, needs Docker and a
pinned image), `cargo-zigbuild` (zig as the linker, a new tool to pin), or the native build above.

## Decision

1. **Native builds, no cross tool.** `macos-26` builds both Apple targets (x86_64 as a cross target
   with the Xcode toolchain), `ubuntu-24.04` builds `x86_64-unknown-linux-musl` and
   `ubuntu-24.04-arm` builds `aarch64-unknown-linux-musl`. `cross` and `cargo-zigbuild` are chosen
   only if a native build stops working, for example when a C dependency is added; that is a new
   decision then, and the static check in the workflow (no `NEEDED` entry, no interpreter) is what
   would show it.
2. **The target is added in the job**, with `mise exec -- rustup target add "$TARGET"`, not through
   the `targets` option of `mise.toml`, so `mise.toml`, `mise.lock` and rust.yml do not change.
   `mise.lock` keeps its platforms (`linux-x64`, `macos-arm64`): the rust entry has no per-platform
   part, and the arm64 Linux runner installs only rust. If a run shows otherwise, the lockfile gets
   `linux-arm64`.
3. **A `dist` profile** in the workspace `Cargo.toml` (inherits `release`; `strip`, fat LTO,
   `codegen-units = 1`). Only `mise run dist:build` and the release workflow use it; `install:local`
   and developer builds keep `release`. On macOS arm64 it gives 4.8 MB against 8.1 MB.
4. **Archives** are `alz-<version>-<target>.tar.gz`, holding a folder of that name with `alz`,
   `LICENSE` and `README.md`. Each has `<archive>.sha256`, and the release has one `SHA256SUMS` and a
   GitHub build attestation per archive. The names carry the OS and architecture keywords that
   mise's github backend scores (`aarch64`, `x86_64`, `darwin`, `linux`, `musl`).
5. **Gates.** In the workflow, the tag must be `v<semver>` (no build metadata) and its version must
   equal `crates/alz/Cargo.toml`'s; the tagged commit must be on the default branch; the `release`
   environment must exist with at least one reviewer, because a job that names a missing environment
   creates it without protection. All three fail before anything is built. The release job runs only
   for the push of a tag (`github.event_name == 'push'`), never for a manual run on a tag. Only the
   release job has `contents: write`, `id-token: write` and `attestations: write`, and the write token
   reaches only the steps that call the API. Before it publishes a draft release it verifies each
   archive's attestation, from the bundle and online, against the repository, this workflow file, the
   tag, the commit (`--source-digest`) and no self-hosted runner, and it checks that the tag still
   names the built commit.

   **These in-workflow gates are not the security boundary.** They run from the `release.yml` of the
   tagged commit itself, so a person who can push a tag can push one whose workflow leaves them out;
   they catch mistakes. The gates that hold are the owner's settings outside the workflow: the tag
   ruleset on `v*` (creation, update, deletion and non-fast-forward restricted to the owner), and the
   `release` environment's required reviewer and its `v*` tag policy.
6. **Runners are named**, not `-latest`, so a release does not change its build machine when
   GitHub moves a label. Raising an image is routine upkeep, done as its own change.
7. **Build proof before a tag.** The build matrix also runs on a pull request that changes the
   release inputs and on `workflow_dispatch`, without attesting or releasing.

## Consequences

- `x86_64-apple-darwin` is tier 2: if Rust demotes it or GitHub retires the Apple silicon runner,
  the Intel archive is dropped by a new decision.
- Tier 2 targets are not tested by the Rust project on every change. The workflow runs
  `alz --version` on each binary the runner can run (the Intel one through Rosetta, a warning if the
  runner has none), and the spec tests run on the host targets in rust.yml, not on the musl builds.
- The first tag is the first run of the attest, verify and release steps. They are checked by
  reading, by `actionlint` and `zizmor`, and, for the scripts, locally, not by a run.
- The owner's settings are part of the release design: the `release` environment (required reviewer,
  `v*` tag policy) and the tag ruleset on `v*` exist (TASK-55.8.1). Weakening either removes a real
  gate, and the workflow cannot restore it.
- A new C dependency, or a change of `crt-static` or of the musl target list, reopens decision 1.
