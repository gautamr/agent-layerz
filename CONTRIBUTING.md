# Contributing to agent-layerz

This guide is for people who change agent-layerz itself. To install and use `alz`, read the
[README](README.md).

## Set up

You need [mise](https://mise.jdx.dev), git 2.30 or newer and a POSIX shell (macOS or Linux).
mise installs everything else at the versions `mise.toml` pins: the Rust toolchain with rustfmt
and clippy, cargo-deny, cargo-audit, actionlint and zizmor.

```sh
git clone https://github.com/gautamr/agent-layerz.git
cd agent-layerz
mise trust      # the first time: allow mise to use this repository's mise.toml
mise install
mise run rust:check
```

Never install these tools globally for this repository. A global `cargo install` of cargo-deny
or cargo-audit is ignored: the tasks run the pinned binaries and fail if the versions differ.

## Use `alz` while you change it

Keep a stable `alz` for your own repositories and try your working copy under another name.

| You want | Run |
| --- | --- |
| A stable `alz` on your `PATH`, built from `main` | `git switch main && mise run install:local` |
| Your working copy installed as `alz-dev`, beside the stable one | `ALZ_NAME=alz-dev mise run install:local` |
| Your working copy without installing it | `mise run rust:build` in the clone, then `<clone>/target/release/alz <command>` from any folder |

`install:local` builds from the locked dependencies and installs one regular file at
`~/.local/bin/alz`, never a symlink. `PREFIX` (installs to `$PREFIX/bin`), `BIN_DIR` and
`ALZ_NAME` change the place and the name. Run it again to update. It prints the version, the git
revision (with `-dirty` for uncommitted changes) and the SHA-256 of the installed file.

Try `alz-dev` in a scratch repository first: `alz build` writes files into the repository it
runs in.

## Checks

| When | Run | What it does |
| --- | --- | --- |
| Before every push | `mise run rust:check` | Format check, clippy with `-D warnings`, every test |
| Before a pull request | `mise run rust:ci` | `rust:check`, rustdoc with warnings as errors, the MSRV check, cargo-deny and cargo-audit |
| After changing `.github/workflows/` | `mise run workflows:lint` | actionlint, and zizmor's security checks |
| After changing `scripts/release/` | `mise run scripts:test` | Tests of the release scripts, including the changelog rule (`rust:ci` runs them too) |
| After changing `.layer/` | `mise run alz:build`, then `mise run alz:check` | Rebuild this repository's agent config and check it is current |

`mise run test` and `mise run lint` run the two halves of `rust:check` on their own.

CI runs the same mise tasks. On macOS and Linux it runs `rust:check` and `rust:doc`. On Linux it
also runs `rust:msrv`, `rust:deny`, `rust:audit`, `alz:check -- --skip-identity` and
`workflows:lint` and `scripts:test`. Before a pull request, run `rust:ci` and `alz:check`, and `workflows:lint`
when you changed a workflow. The `changelog` workflow runs on every pull request; see
[Changelog](#changelog).

## This repository builds itself

`alz` manages this repository's own agent configuration. `AGENTS.md`, `CLAUDE.md`, `.claude/`,
`.mcp.json` and `layer.lock` are generated from two layers: the public personal layer, which
`layer.yaml` names as a pinned `github:` source, and the repo layer in `.layer/`.

- Never edit a generated file. Change `.layer/`, then run `mise run alz:build`. Commit the
  source change and the generated files together.
- `alz:build` and `alz:check` build `alz` from your working copy first, so a change to the code
  can change the generated files too. `alz:check` fails when they are out of date.
- The first build fetches the personal layer into the layer cache,
  `${XDG_CACHE_HOME:-~/.cache}/agent-layerz`, which needs network access. Later builds use the
  cache.
- `alz check` also compares your git identity with the one the personal layer declares. If you
  are not the owner, run `mise run alz:check -- --skip-identity`, as CI does. A stack that
  declares `commit_identity: each-person` has no such check.

## Code map

| Path | Holds |
| --- | --- |
| `crates/alz-core` | The pure domain: the stack, merge rules per item type, adoption planning, rendering, the output checks, the leak guard and secret scan, identity checks. No file system, process or environment access. |
| `crates/alz-adapter` | The adapter contract: the model, the descriptor, the output and the `Adapter` trait. |
| `crates/alz-target-claude` | The Claude Code adapter. It depends only on `alz-adapter`, so it cannot reach core internals or do I/O. |
| `crates/alz-io` | Every effect (files, git, the layer cache, the terminal, processes) behind capability types. |
| `crates/alz` | The thin binary: it wires the capabilities together and owns the exit codes. |
| `crates/alz-test-support` | Test helpers. |
| `fixtures/` | The input repositories of the acceptance suite (spec §13), with their layers. |
| `crates/alz/tests/fixtures/golden/` | The files each of those repositories must build to; its README says how they are kept. |
| `docs/LAYERING-SPEC.md` | The contract: what `alz` must do. |
| `docs/algebra.md` | The merge structures, their laws and the tests that check them. |
| `docs/spec-coverage.md` | Which test proves each requirement of the spec; a test fails when it is out of date. |
| `backlog/decisions/` | Recorded decisions, cited in the code and the spec as `decision-N`. |
| `docs/target-facts.md` | Verified facts about Claude Code and Codex. |

Code follows the rules in `.claude/rules/rust.md`: a functional style, typed errors and effects
kept at the edges, in `alz-io`. A new dependency needs a recorded decision first (the
`record-decision` skill).

## The spec, tests and target facts

- **The spec is the contract.** A change in behaviour changes `docs/LAYERING-SPEC.md` in the same
  pull request.
- **Tests come from the spec.** A test asserts what a section of the spec requires, not what the
  code happens to do. Write it first and watch it fail. Unit tests sit beside the code, and
  integration and command tests are in `crates/*/tests/`. The acceptance tests of spec §13 build
  whole repositories: the inputs are in `fixtures/NN-<topic>/`, and the expected output is in
  `crates/alz/tests/fixtures/golden/`. The `spec-test` skill in `.claude/skills/spec-test/` says
  which kind of test fits a requirement and how to write it, and `docs/spec-coverage.md` must
  name the new test.
- **Adapters rely only on recorded facts.** An adapter may depend on how Claude Code or Codex
  behaves only when `docs/target-facts.md` records that behaviour, with how it was checked:
  SMOKE (observed by running the tool), HELP (its `--help`), DOCS (vendor documentation, cited)
  or UNVERIFIED (do not build on it). The `verify-target-fact` skill describes the method. Never
  write to `~/.claude*`, `~/.codex*` or another account folder to run a check.
- **Repository content is untrusted.** `layer.yaml`, `layer.lock` and remote layers are
  validated before they reach the file system or a subprocess. A change that reads layer
  content, writes or deletes files, runs git or handles hooks, permissions or secrets gets a
  security review; the `threat-model` skill has the checklist.

## The algebra in practice

Most values a layer can set merge through a small algebraic structure with written laws:
last-writer-wins, a union, a list edit, a rule chain, a deep merge, or a floor that only gets
stricter. Where security is at stake, the merge also refuses a value that would loosen what a
more general layer set. [docs/algebra.md](docs/algebra.md) states each structure, its laws, the
refusals and the property tests that check them. When you add something a layer can set, first
choose the structure it merges with.

Say a new setting must only get stricter down the stack, as permission modes do. Order its
values from loosest to strictest and use `Floor`, whose merge is `max`:

```rust
use alz_core::merge::{Floor, OrderedSet};

/// How much a session may do on its own, loosest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Autonomy {
    Free,
    Ask,
    ReadOnly,
}

#[test]
fn a_repo_layer_cannot_loosen_what_the_personal_layer_set() {
    let personal = Floor::at(Autonomy::Ask);
    let repo = Floor::at(Autonomy::Free);
    assert_eq!(personal.merge(repo).get(), Some(&Autonomy::Ask));
}

#[test]
fn a_union_keeps_every_earlier_rule() {
    let personal: OrderedSet<&str> = ["read:.env*"].into_iter().collect();
    let repo: OrderedSet<&str> = ["bash:rm -rf *", "read:.env*"].into_iter().collect();
    assert_eq!(personal.merge(repo).as_slice(), ["read:.env*", "bash:rm -rf *"]);
}
```

A union alone does not stop a layer from removing a rule: a list a layer can edit with `-[…]`
or `[…]` also needs the merge to refuse an edit that drops an inherited rule, as the permissions
merge does for `deny`. The examples prove two cases. A law covers every case, so state it as a property and let
[proptest](https://proptest-rs.github.io/proptest/) generate the inputs:

```rust
use proptest::prelude::{prop_assert, proptest, Just, Strategy};

fn floors() -> impl Strategy<Value = Floor<Autonomy>> {
    proptest::option::of(proptest::prop_oneof![
        Just(Autonomy::Free),
        Just(Autonomy::Ask),
        Just(Autonomy::ReadOnly)
    ])
    .prop_map(|level| level.map_or_else(Floor::default, Floor::at))
}

proptest! {
    #[test]
    fn a_later_layer_never_lowers_the_floor(earlier in floors(), later in floors()) {
        prop_assert!(earlier.clone().merge(later) >= earlier);
    }
}
```

When no existing structure fits, write a new one in `crates/alz-core/src/merge/algebra/`:

1. Give it a `merge(self, later)` method, where `later` is the more specific value.
2. State its laws in its doc comment, and its exceptions too: `Tree::deep_merge` is associative
   only over trees of one shape, and its tests show the counterexample.
3. Give each law a property test: at least associativity and the identity, plus idempotence,
   commutativity or monotonicity where the rule needs them. If a looser value must be refused,
   test that the merge refuses it and names the layer.
4. State the merge rule in `docs/LAYERING-SPEC.md` §7 and add the structure to docs/algebra.md.

## Write an adapter for another coding agent

`alz` turns one neutral model into each coding agent's native files through an adapter. The
Claude Code adapter is complete. Adapters for the others are wanted, and each one makes every
layer work in one more tool:

| Coding agent | Adapter |
| --- | --- |
| Claude Code | ✅ Complete (`crates/alz-target-claude`) |
| OpenAI Codex CLI | 🔜 Planned; its facts are partly recorded in `docs/target-facts.md` |
| Gemini CLI, GitHub Copilot, Cursor, OpenCode, Windsurf and others | 🙋 Wanted |

An adapter is a pure function from the model to files. It depends only on the `alz-adapter`
crate, so it cannot do I/O or reach core internals. To write one:

1. Open an issue with the **Adapter for a coding agent** form. It asks for the agent's native
   files and the facts you can check.
2. Record those facts in `docs/target-facts.md` with their evidence level. The
   `verify-target-fact` skill describes the method.
3. Read the adapter contract in [spec §8](docs/LAYERING-SPEC.md#8-target-adapters) and the
   `Adapter` trait in `crates/alz-adapter`. Use `crates/alz-target-claude` as the example.
4. Write the adapter as a new `crates/alz-target-<agent>` crate, with tests from the spec.

## Work and pull requests

- Work is tracked on a [Backlog.md](https://github.com/MrLesk/Backlog.md) board in `backlog/`.
  Read and change it with the `backlog` CLI, never by editing its files. Pick a task, or open an
  issue to propose one. The issue forms are for a bug report, a feature request and an adapter
  for a coding agent. A feature request asks how the new setting merges.
- One task, one pull request. The pull request template lists the checks and asks for the
  commands you ran.
- Commit messages follow [Conventional Commits](https://www.conventionalcommits.org) and end
  with the task ID, for example `feat(adopt): adopt hand-written hooks (task-12)`.
- Commit under your own name. While the generated `AGENTS.md` has a `Commits` section that names
  the owner's identity, because the owner's personal layer declares it, that section applies only
  in the owner's clone: in yours, tell your coding agent to commit as you. Once the repository
  declares `commit_identity: each-person`, the section names no one and tells every agent to
  commit under the git identity of the person at the clone. Either way, an agent's commit ends
  with a `Co-Authored-By:` trailer naming the agent.
- Releases are published only by CI. Never publish, tag or yank a release from your machine. See
  [Releases](#releases).
- This repository is public. Never put client, employer or private project names, secrets or
  paths from your machine into code, tests, docs, tasks or commit messages.

## Changelog

`CHANGELOG.md` is the one place where changes for users are written, by hand, in the pull request
that makes them. It is not generated from commit messages: a line says what a user of `alz` sees,
in plain words. `scripts/release/release-notes.sh` turns a version's section into the body of its
GitHub release, so what you write here is what users read.

- **Which changes need a line:** behaviour (what a command does, prints or refuses), the CLI (a
  command, flag, exit code or error name), the generated output, the layer format, and anything
  that changes security (a new check, a stricter rule, a fixed hole). So does a change to what a
  release carries or how it installs. A refactor with byte-identical output, tests, docs and board
  changes do not.
- **Where:** under `## [Unreleased]`, in the heading that fits: `### Added`, `### Changed`,
  `### Deprecated`, `### Removed`, `### Fixed` or `### Security`
  ([Keep a Changelog](https://keepachangelog.com/en/1.1.0/)). The release pull request moves the
  section under the version's heading.
- **Citation:** each entry (a bullet, which may wrap over several lines) ends with one parenthesised
  group before its full stop, naming the task or decision it comes from, for example
  `(decision-54, TASK-179)` or `(spec §7.14, decision-52, TASK-153.9.5.2)`. IDs are `TASK-<n>`
  with an optional `.<n>` per sub-level, upper case, and `decision-<n>`, lower case, separated by
  commas; a spec section may stand in the group too. The group is for tools: the release
  reconcile (TASK-182) and the changelog mode planned for arz (ARZ-39) read it to match an entry
  with the board and the commits of the release, so keep the shape.

CI checks the rule on every pull request (`.github/workflows/changelog.yml`, the script
`scripts/release/check-changelog.sh`). The job fails when a pull request changes
`crates/<crate>/src/**`, or a crate's `Cargo.toml` or `build.rs`, and the `Unreleased` section
is the same as before. The crate `alz-test-support`, tests, fixtures, the spec and other docs, the
board, `.layer/`, the workflows, and the root `Cargo.toml` and `Cargo.lock` do not count by
themselves: a behaviour change touches the code, which does. So a workspace dependency bump (the
root `Cargo.toml` and `Cargo.lock`) passes, and only a change to a crate's own `Cargo.toml` trips
the check.

The check looks at paths only, so a reviewer asks for a line in what it cannot see: a change to
what a release carries or how it installs (the release workflow and scripts), and a security fix
that only changes `Cargo.lock`, which still needs a `### Security` line by the policy above.

The `no-changelog` label stands for "users see no difference". A maintainer adds it to a pull
request that trips the check for that reason (a refactor, an internal fix). The owner creates the
label once (`gh label create no-changelog --repo gautamr/agent-layerz --description "No
user-visible change: skips the changelog check"`). The job runs again when a label is added or
removed, or when the pull request is edited, which includes a change of its base branch.

A release-candidate bump (`crates/alz/Cargo.toml` to `0.7.0-rc.1`) leaves `[Unreleased]` alone on
purpose: `release-notes.sh` gives a release candidate that section as its notes, and the version
heading appears only at the final release. That pull request takes the `no-changelog` label.

## Releases

The owner publishes a release by pushing a tag `v<version>`, and CI does the rest
(`.github/workflows/release.yml`). The tag must equal the version of `crates/alz`. CI builds the
four binaries (`aarch64` and `x86_64` macOS, static `x86_64` and `aarch64` Linux). A `packages` job
for each Linux architecture then takes that target's archive, checks it against its sum, wraps its
`alz` in a `.deb` and an `.rpm` with nfpm (decision-54; the config and scripts are in
`scripts/release/`), proves each package holds that binary byte for byte, builds them twice to
prove the bytes are the same, installs the `.deb` with `apt` on its own Ubuntu runner and the `.rpm`
with `dnf` in a Fedora container, runs `alz --version`, and removes them. nfpm and these root
commands never run in the build job. The release job waits for the owner's approval in the
`release` environment. It then takes from each build artifact only the files that artifact is for,
compares each package's binary with its archive's again, attests each archive and package, and
creates the GitHub release with their SHA-256 sums. No token or secret is involved.

To check a change to the release build before any tag exists, open a pull request: a change to the
workflow, `scripts/release/`, `mise.toml`, `mise.lock` or `crates/alz/Cargo.toml` runs the four
builds, the package build and install checks, and a dry run of the crates job (`cargo package`, no
token) without attesting or publishing (it is not a required check). `crates/alz/Cargo.toml` stands for a release pull request, because the tag must equal alz's
version; a plain dependency bump touches only `Cargo.toml` at the root and `Cargo.lock`, so it does
not build four binaries. To run the same checks on any branch, start the workflow by hand (Actions,
release, Run workflow) and leave the tag empty. To build one target on your own machine with the
release profile, run `TARGET=<triple> mise run dist:build`; the binary is `target/<triple>/dist/alz`.
After changing the workflow, run `mise run workflows:lint`.

### crates.io

After the GitHub release, a final tag publishes the crates to crates.io (decision-43): `alz`,
`alz-adapter`, `alz-core`, `alz-io` and `alz-target-claude`; `alz-test-support` is never published.
The `crates` job runs in the `release` environment, so the owner approves it a second time. It has
no stored token: `rust-lang/crates-io-auth-action` trades the job's OIDC identity for a token that
lasts 30 minutes, and crates.io accepts it only for the repository, workflow file and environment
configured below. It publishes each crate whose exact version is not on crates.io yet, in
dependency order, with `cargo publish --locked` from the tagged commit; a library that did not
change keeps its version and is skipped. A pre-release tag (`v0.5.0-rc.1`) is never published
there.

If the job fails part-way, re-run it (the crates already published are skipped).

One-time setup by the owner, for each of the five crates (crates.io, signed in as an owner of the
crate):

1. Open `https://crates.io/crates/<crate>/settings`: the crate page, then **Settings**, then
   **Trusted Publishing**, then **Add**.
2. Publisher: **GitHub**. Repository owner `gautamr`, repository name `agent-layerz`, workflow
   filename `release.yml`, environment name `release`. Save.
3. When all five are set, revoke the API token that made the first local publish
   (`https://crates.io/settings/tokens`).

Check that the `release` environment (repository Settings, Environments) still requires a reviewer.

To publish an existing tag that never reached crates.io (a release made before this job existed),
run the workflow by hand with the tag:

```sh
gh workflow run release.yml --repo gautamr/agent-layerz --ref main -f tag=v0.4.0
```

The run skips the builds and the GitHub release, checks the tag (format, final release, a commit on
the default branch), checks out that commit, publishes the crates whose version is missing, and
waits for the `release` environment's approval. The workflow and scripts are those of `main`; the
code is the tag's. The environment allows only `v*` tags, so before the first manual run add the
`main` branch under **Deployment branches and tags** of the `release` environment, and remove it
after. Without it the run is refused. A tag whose own `release.yml` has the crates job can instead
be run on itself with `--ref v0.5.0`.

Publish only the newest tag you want on crates.io. crates.io accepts an older version after a
newer one, but nobody gains from it, and a later release publishes any library version that is
still missing.
