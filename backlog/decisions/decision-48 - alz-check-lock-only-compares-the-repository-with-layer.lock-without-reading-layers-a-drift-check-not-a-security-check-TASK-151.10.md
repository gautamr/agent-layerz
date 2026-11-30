---
id: decision-48
title: >-
  alz check --lock-only compares the repository with layer.lock without reading
  layers; a drift check, not a security check (TASK-151.10)
date: '2026-11-30T14:28:00Z'
status: accepted
---
## Context

`alz check` (spec §10, §10.3) rebuilds the stack in memory and compares the repository with that
build and with the lock. So it has to resolve every layer: it fetches `git:` and `github:` layers
into the layer cache, runs git, and reads unpinned `path:` layers outside the repository. A team that
stacks a private team layer would then need a credential for that layer in the CI of every
repository built from it. The team pilot (TASK-151) wants CI to prove something weaker without that
credential: the committed generated files are unedited and match `layer.lock`.

The facts this relies on, in the current code and spec:
- `layer.lock` records `sha256:<hex>` for every generated file under `files`, in name order (§5.3),
  read under the strict rules of §5.3 "Reading the lock" (`crates/alz-core/src/lock/lock_file.rs`).
- The `.gitattributes` block (§4.3) is a function of `layer.yaml`'s `path:` entries and the
  generated paths only (`crates/alz-core/src/render/gitattributes.rs`, `block(tree, folders)`), and
  the generated paths are the keys of the lock's `files`.
- The protected set and the managed folders come from `layer.yaml` (`protected_paths`, `targets`)
  and the adapters' descriptors, not from layers (`crates/alz-core/src/render/rendered.rs`).
- `options.commit_generated` is in `layer.yaml` (§5.2, §8.3).
- The commit identity (§7.12) and the account declaration (§7.13) are declared by layers.
- The content hash of an unpinned `path:` layer inside the repository can be computed from the
  working tree (§5.3 "What the content hash covers"), with no cache and no git.
- The lock is repository content and untrusted (§5.3, §9).

## Decision

1. **Name.** A flag on `alz check`: `alz check --lock-only`. Compared:
   - A flag keeps one command for "is the committed output current", with its exit codes, its
     failure line and its place in the mise tasks and the Stop hook, and it sits beside the planned
     `alz check --local` (§4.6). The risk, a weaker check mistaken for the full one in a CI log, is
     met by a pass line of its own that says the layers were not read.
   - A new command (`alz verify`, `alz check-lock`) is more visible in a log, but duplicates the
     output contract of `check`, and `verify` suggests the security guarantee this check does not
     give.
   - Among flag names, `--locked`, `--offline` and `--frozen` are refused: in cargo they still
     resolve or build, so each reads as "the same check without the network", which this is not.
     `--lock-only` says what the repository is compared with.
2. **What it proves.** Without reading any layer outside the repository, the layer cache, git, the
   network or the account files:
   - every path the lock lists under `files` exists as a regular file whose bytes hash to the
     recorded value;
   - no file in a folder the targets manage (for Claude `.claude/agents`, `.claude/skills`,
     `.claude/rules`, `.claude/hooks`) is missing from the lock, unless it is protected;
   - the `.gitattributes` block is the one a build with the lock's files would write (§4.3), unless
     a protected path covers `.gitattributes`;
   - there is no `AGENTS.override.md` (§4.3), and the `.gitignore` and `.gitattributes` marker
     lines make one block or none, as in `alz check`;
   - the lock is the text alz writes for its values, its `layers` are the stack of `layer.yaml`
     (same number, each `source` as written), and each unpinned `path:` layer inside the repository
     still has the `contentHash` the lock records.
3. **What it cannot prove**, and the docs say so: that the lock matches the layers it names (their
   commits, their content), that the files are what a build of those layers would make, the
   executable bit of a generated file (the lock does not record it), the settings of `layer.yaml`
   other than the stack, `protected_paths` and `commit_generated`, the commit identity, and every
   check a build makes on layers (schema, leak guard, secret scan, security floor, budgets).
4. **Messages.** Codes are reused; no new code. In name order of the paths, then the blocks, then
   the lock, as `alz check` orders them:
   - `error [check] <path>: missing`; `error [check] <path>: differs from layer.lock`;
     `error [check] <path>: is not listed in layer.lock`;
   - a listed path that is a link, under a link, not a regular file or larger than 1048576 bytes is
     the error `collision` with the message of §4.3, as in `alz check`;
   - `error [check] .gitattributes: the agent-layerz block is missing or out of date`, as in
     `alz check`;
   - `error [check] layer.lock: missing`; `error [check] layer.lock: lists <path>, which a build
     never generates`; `error [check] layer.lock: out of date: its layers are not the stack of
     layer.yaml`; `error [check] layer.lock: out of date: layer '<name>' changed since the lock was
     written`; `error [check] layer.lock: out of date: it is not the text alz writes`;
   - then `check failed: run \`alz build\` and commit the result`;
   - on success, on standard output: `check passed (lock only): <n> generated files match
     layer.lock; the layers were not read`.
5. **Exit codes.** Those of §10.1: 0 passed (warnings allowed), 1 any error (an invalid manifest or
   lock included), 2 a usage error, 70 an internal failure. No new exit code.
6. **Missing or edited lock.** A missing lock is `layer.lock: missing`, exit 1. A lock that does
   not pass §5.3 "Reading the lock" is the error `lock` and stops the command. An edited lock is
   caught only when the files no longer hash to it, when it lists a path a build never lists, when
   its text is not the text alz writes, or when its stack or an in-repository layer hash no longer
   matches.
7. **Commit identity and the account note.** Both come from layers, which `--lock-only` does not
   read, so neither runs: no git command, no account file. `--skip-identity` may be given with it
   and changes nothing.
8. **`protected_paths`.** The protected set is the one a build uses (§4.5, adapter patterns and
   `protected_paths` of `layer.yaml`). A protected path is never opened. A protected file in a
   managed folder is never extra. A lock that lists a protected path, or an input of alz
   (`layer.yaml`, a file of a `path:` layer inside the repository, `layer.lock`, `.gitignore`,
   `.gitattributes`), is the lock error above, because a build never lists one.
9. **`commit_generated: false`.** The generated files are not committed then, so there is nothing
   to compare in CI: `--lock-only` is the error `check` at `layer.yaml` with the message
   `--lock-only compares committed output, and options.commit_generated is false; run alz check`,
   exit 1.
10. **Trust.** Whoever can change the generated files in a change can change `layer.lock` to match:
    an edited lock with edited files passes. `--lock-only` is a drift check that catches hand edits
    and forgotten rebuilds, not a security check. A repository that relies on its layers' security
    items (deny rules, locked hooks, the floor) must still run the full `alz check` where the
    layers can be read, on the protected branch or on a schedule, or review the generated files in
    every change. The spec, the README and the CHANGELOG entry say this.

## Consequences

- A new option of a built command is a user-facing addition: a minor version and a CHANGELOG entry.
  The lock format and the generated output do not change.
- CI of a repository that stacks a private layer can run `alz check --lock-only` with no credential
  and no cache. The full `alz check` stays the default, for the Stop hook and wherever the layers
  can be read.
- The pass line differs from the full check's, so a log shows which check ran.
- The core gains one pure decision over the lock, the manifest, what the writer observed and the
  in-repository layer hashes. The protected set, the managed folders and the `.gitattributes` block
  are computed by functions shared with the build, so the two modes cannot disagree about them.
- Law: wherever `alz check` passes, `alz check --lock-only` passes; each drift case that fails
  `--lock-only` also fails `alz check`.
- The planned `alz check --local` (TASK-153.2) decides how it combines with `--lock-only`.
- A later lock version could record `layer.yaml`'s hash and the executable bits, so that
  `--lock-only` also covers them; that is a lock format change and needs its own decision.
