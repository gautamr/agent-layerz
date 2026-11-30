---
id: TASK-151.10
title: >-
  Let alz check verify generated files against layer.lock without fetching
  remote layers
status: Done
assignee:
  - '@architect'
created_date: '2026-11-30T10:17:00Z'
updated_date: '2026-11-30T16:47:00Z'
labels:
  - area:spec
  - area:ci
milestone: m-9
dependencies: []
parent_task_id: TASK-151
priority: medium
ordinal: 266390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
alz check rebuilds from the layers, so CI must be able to fetch every remote layer, which for a private team layer means a credential in every repository's CI. A team pilot wants CI to prove that the committed output is unedited and matches the lock, without access to the private layer. Decide what such a check can and cannot prove (it cannot prove the lock matches the layers) and how it is named. Found while designing the team pilot (TASK-151).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 The spec defines the check, what it proves and what it does not, and its exit codes
- [x] #2 A command test runs it with no network and no layer cache and it passes on an unedited build and fails on an edited generated file
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
### Decision and spec

decision-48 (proposed; the owner accepts it before implementation starts). The spec draft is already written, uncommitted, in the architect's worktree: the §10 table row for `alz check` (a planned sentence) and the new §10.4 "Checking against the lock alone (planned)". The spec-coverage rows are planned with TASK-151.10, and the guard passes. The implementation PR carries that draft and turns it into built text.

### Spec changes in the same PR

- §10 table: the command cell becomes `alz check [--skip-identity] [--lock-only]`, and the planned sentence becomes built text.
- §10.4: drop "(planned)" from the heading and the italic planned line. Turn the six planned rows in docs/spec-coverage.md into covered rows that name the tests below. The anchor names stay the same.
- §10.1 "Build and command diagnostics", row `check`: add "and in `alz check --lock-only`, a listed file that is missing or differs, an unlisted file in a managed folder, the lock's own lines and `commit_generated: false` (§10.4)". No new code is added, so crates/alz/tests/diagnostic_codes.rs needs no new case.
- README: document `--lock-only` and say that it is a drift check, not a security check. CHANGELOG: an Added entry and a note about the same limit.

### User-facing change

This adds an option to a built command, so it ships with a minor version (0.3.0) and a CHANGELOG entry. The lock format and the generated output do not change, so golden trees and existing locks stay byte-identical.

### Design (gr-rust, doc-6, decision-22)

Types and states:
- `cli::CheckArgs` gains `lock_only: bool` (`--lock-only`). check.rs turns the arguments into `enum CheckMode { Rebuild { skip_identity: bool }, LockOnly }`. `LockOnly` holds no identity choice, so it cannot reach the identity step or the account note. `--skip-identity` given with `--lock-only` is accepted and does nothing.
- alz-core, a refactor that produces byte-identical output:
  - `render::Territory { managed_folders, protected: Protected, inputs: Inputs }` with `Territory::of(manifest, registry)`, moved out of `render()` (rendered.rs lines ~108-127) and out of `pipeline::inputs_of`. Both `render()` and the lock-only check call it.
  - `gitattributes::block_of_paths(paths, folders)`. `block(tree, folders)` becomes a call of it over the tree's paths.
- alz-core, new module `render::lock_check`, pure and total:
  - `enum LockFinding { Missing(SafeRelPath), Differs(SafeRelPath), Unlisted(SafeRelPath), Collision(Collision), GitattributesOutOfDate, NeverGenerated(SafeRelPath), StackMismatch, LayerChanged(LayerName), NotCanonical }`.
  - `struct LockCheck { findings: Vec<LockFinding>, files: usize }`, kept in the order of §10.4 "Output".
  - `fn paths_to_observe(lock, territory) -> Vec<SafeRelPath>`: the lock's files without the protected paths and the inputs, so those are never opened.
  - `fn check_against_lock(lock, lock_bytes, manifest, territory, disk, repo_layers: &[(Source, ContentHash)]) -> LockCheck`.
  - `fn refuse_uncommitted(manifest) -> Option<Diagnostic>` handles `commit_generated: false` before anything is read.
- alz-io, two capabilities:
  - `RepoRoot::observe_paths(paths, managed_folders) -> Result<Disk, RepoError>`. It makes the same reads as `observe`, over paths instead of a `FileTree`, and `observe` calls it.
  - `resolve::working_tree_layer(env, directory) -> Result<LayerContents, Diagnostics>`, the unpinned `path:` walk moved out of `StackResolver::working_tree` (stack.rs:202). `StackResolver` calls it. It makes no cache location and runs no git.
- alz binary: `check::run_lock_only`. The steps are open the repository, read layer.yaml and the lock (`lint::read_stack`), print `layer.lock: missing` and stop when the lock is absent, refuse `commit_generated: false`, compute the territory, observe the paths, walk each unpinned in-repository `path:` entry, run `check_against_lock`, scan for `AGENTS.override.md`, then print. It never builds a `StackResolver`, an identity `Step`, `allow_note` or a `CacheLocation`.

Capabilities each step needs: `RepoRoot` to read, plus `EnvSnapshot`, which only `RepoRoot::at` and `Dir::open` need for their account-folder refusal. No cache, no git runner, no state directory and no account files.

Laws the tests state:
1. Weaker check: wherever `alz check` passes, `--lock-only` passes.
2. Drift: every drift case below fails both `alz check` and `--lock-only`.
3. Isolation: `--lock-only` writes and creates nothing (home, cache and repository are the same before and after), runs no git, and gives the same result with the layer sources and the cache gone.
4. Trust, pinned so nobody reads it as a security check: an edited file plus a matching edited lock passes `--lock-only` and fails `alz check`.
5. The shared parts agree by construction: `Territory::of` is what `render` uses, and `block_of_paths` over a tree's paths equals `block(tree)`.

### Tests

New command tests in crates/alz/tests/lock_only_check.rs, modelled on cache_acceptance.rs (its own HOME and XDG_CACHE_HOME, a `git:file://` layer repository as the remote, and `path:./.layer`):
1. `lock_only_passes_on_an_unedited_build_with_no_network_and_no_layer_cache` (AC #2): build with cache A, remove the layer repository, then run with a fresh empty HOME and cache B and with PATH holding no git. It exits 0, standard output is exactly `check passed (lock only): <n> generated files match layer.lock; the layers were not read`, standard error is empty, cache B does not exist and the repository is byte-identical. In the same setup `alz check` exits 1, which shows the layers cannot be reached.
2. `lock_only_fails_on_an_edited_generated_file` (AC #2): the same setup with one byte added to a generated file. It exits 1 and prints `error [check] <path>: differs from layer.lock`, then `check failed: run \`alz build\` and commit the result`, with standard output empty.
3. A listed file that is gone gives `missing`. A hand-added `.claude/agents/x.md` gives `is not listed in layer.lock`. A protected file in a managed folder is not reported.
4. A removed `.gitattributes` block gives the same line as `alz check`. A `.gitattributes` that a protected path covers is not asked for.
5. An edited `.layer/` file with no rebuild gives `layer.lock: out of date: layer '<name>' changed since the lock was written`. A stack entry added to layer.yaml gives `... its layers are not the stack of layer.yaml`. A lock reformatted as valid JSON gives `... it is not the text alz writes`.
6. A lock that lists a protected path whose file has mode 000 gives `lists <path>, which a build never generates` and no `write` error, which shows the file is never opened.
7. A missing lock gives `layer.lock: missing` and exit 1. An invalid lock gives `error [lock]` and exit 1. `commit_generated: false` gives the error at layer.yaml and exit 1.
8. A listed path that is a link gives the collision line `alz build` prints.
9. With a declared commit identity and a wrong git identity, `alz check` fails and `--lock-only` passes, with and without `--skip-identity`. A fake git on PATH records no call.
10. `an_edited_lock_with_edited_files_passes_lock_only_and_fails_the_full_check` (law 4).
11. A table-driven drift test (law 2), and `--lock-only` passes on the repository where `alz check` passes (law 1).
12. Unit tests in alz-core: each finding, the order of the findings, the count, `paths_to_observe` leaving out protected paths and inputs, and `block_of_paths` equal to `block`.
13. command_line.rs: `alz check --help` lists `--lock-only`.

### Untrusted inputs

- `layer.yaml`: the schema of §5.2.
- `layer.lock`: the reading rules of §5.3 (1 MiB, depth, duplicate keys, `.env` keys refused). Its paths are `SafeRelPath`.
- Each listed file is opened through `RepoRoot` without following a link and read up to 1 MiB. It is hashed and never printed. Paths and layer names are printed stripped.
- The in-repository layer walk uses the build's walk and its limits (§5.3 file names, entries).
- `.gitattributes` and `.gitignore` are read as text, under the UTF-8 and marker rules of §4.3.
- No value from the lock reaches a subprocess or the file system outside the repository.

### Files

crates/alz/src/cli.rs, crates/alz/src/command/check.rs (with check/lock_only.rs), crates/alz/src/command/pipeline.rs, crates/alz-core/src/render/rendered.rs, crates/alz-core/src/render/gitattributes.rs, crates/alz-core/src/render/lock_check.rs (new, with tests), crates/alz-io/src/fs/repo_root.rs, crates/alz-io/src/resolve/stack.rs, crates/alz/tests/lock_only_check.rs (new), crates/alz/tests/command_line.rs, docs/LAYERING-SPEC.md, docs/spec-coverage.md, README.md, CHANGELOG.md.

### Shape of the change

One PR in three commits:
1. The byte-identical refactor (Territory, block_of_paths, observe_paths, working_tree_layer), with golden trees unchanged.
2. `--lock-only` and its tests.
3. Spec, coverage, README and CHANGELOG.

Checks: `mise run rust:check`, `cargo test -p alz-test-support --test spec_coverage`, `mise run alz:check`.

### Risks

- People treat it as a security gate. The distinct pass line, §10.4 and the README guard against this.
- The two modes drift apart. The shared functions and laws 1, 2 and 5 guard against this.
- TASK-153.2 (`--local`) decides how it combines with `--lock-only`.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30 architect: proposed decision-48 (body filled by hand under the owner exception): `alz check --lock-only`, a drift check against layer.lock that reads no layer outside the repository, no cache, no git, no network. Spec draft (§10 table row and a new §10.4, marked planned) and spec-coverage rows follow in the architect's worktree, uncommitted.

2026-11-30 architect: spec draft written, uncommitted, in worktree agent-a9114697242ac803e: docs/LAYERING-SPEC.md (§10 table row for alz check gains a planned sentence; new §10.4 'Checking against the lock alone (planned)') and docs/spec-coverage.md (7 rows for §10.4: 6 planned with TASK-151.10, 1 n/a; summary updated). cargo test -p alz-test-support --test spec_coverage: ok, 9 passed.

2026-11-30 architect: plan written; label needs:owner-approval with the owner questions in a comment (name, scope beyond files and block, commit_generated false, later lock v2, CI guidance). Nothing committed: decision-48's body is in the main checkout's backlog/decisions (board), the spec and coverage draft are in worktree agent-a9114697242ac803e. No Rust written. AC #1 waits for the implementation PR (spec text turns from planned to built), and AC #2 for its command tests. Neither is checked.

2026-11-30 implementer: built in worktree agent-a9114697242ac803e, branch worktree-agent-a9114697242ac803e: 4f1dd08 spec draft, 8e681c3 byte-identical refactor (Territory, block_of_paths, observe_paths, working_tree_layer), 5ed8aad --lock-only with tests, 9b1ab9b docs. rust:check and rust:ci exit 0, alz:check --skip-identity passes. Spec-silent choices: an unlisted file in a managed folder is always 'is not listed' (even a link or a file with the generated mark, which alz check would not flag); the 'check failed: run alz build' line follows comparison findings and a missing lock only, not invalid manifest/lock, an unwalkable in-repo layer or commit_generated false (spec 10.4 reworded). No test yet for the identity case with a declared commit identity and wrong git identity (plan item 9); the no-git run is covered by a fake git on PATH. Not pushed.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-11-30T14:32:00Z

---

Owner approval needed for decision-48 (proposed). Implementation is blocked until it is accepted. The spec draft (§10.4) is ready on the architect's branch.

1. Name. Options: (a) the flag `alz check --lock-only`; (b) `alz check --locked-only`; (c) a new command such as `alz verify`. Recommendation: (a). It keeps one check command and its exit codes, and it sits beside the planned `--local`. It says what the repository is compared with. `verify` would suggest a security guarantee this check does not give, and cargo-style `--locked`, `--offline` and `--frozen` would read as "the same check without the network".
2. Scope beyond the brief's minimum. Options: (a) the files, the managed folders and the `.gitattributes` block only; (b) also check that the lock's layers are layer.yaml's stack, that the lock's text is the text alz writes, and that each unpinned `path:` layer inside the repository still has the content hash in the lock. Recommendation: (b). It catches the most common drift, an edited `.layer/` committed without `alz build`, which (a) passes. It needs no credential and no network.
3. `options.commit_generated: false`. Options: (a) the error `check` at layer.yaml (nothing is committed, so nothing can be compared); (b) compare the working tree anyway. Recommendation: (a).
4. Later lock format work. A lock version 2 could record layer.yaml's hash and the executable bits, so that `--lock-only` also covers them. Recommendation: not now. File a task only if the pilot meets that drift. It is a format change and would need its own decision.
5. Trust. `--lock-only` is a drift check: an edited lock plus edited files passes. Recommendation: the pilot's repositories run `alz check --lock-only` on every change, and run the full `alz check` where the team layer can be read, on the protected branch or on a schedule. The README says this. Confirm that this is the guidance you want.

---

author: @owner
created: 2026-11-30T14:58:00Z

---

Owner accepted decision-48 on 2026-11-30 with every recommendation: the flag name --lock-only; the three extra checks (canonical lock text, the stack, the hash of in-repo layers); commit_generated: false is an error; no lock v2 for now; CI guidance is --lock-only on every change plus the full alz check where the layers can be read. Target release 0.4.0.

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
alz check --lock-only (decision-48) compares the repository with layer.lock alone: no layer outside the repo, no cache, no git, no network. It is a drift check, not a security check, and a test pins that limit. Spec §10.4. Merged in #78, with 13 command tests including one with no network and no cache. Left open: a test with a layer-declared identity and a wrong git identity. Ships in 0.4.0.
<!-- SECTION:FINAL_SUMMARY:END -->
