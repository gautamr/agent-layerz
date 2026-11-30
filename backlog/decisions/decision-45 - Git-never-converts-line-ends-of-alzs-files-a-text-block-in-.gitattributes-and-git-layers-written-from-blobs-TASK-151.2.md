---
id: decision-45
title: >-
  Git never converts line ends of alz's files: a -text block in .gitattributes,
  and git layers written from blobs (TASK-151.2)
date: '2026-11-30T09:53:00Z'
status: accepted
---

## Context

Git for Windows sets `core.autocrlf=true`, and `core.eol`, `text`/`eol` attributes, a global
`core.attributesFile` and filters can also change bytes on checkout. alz hashes and compares bytes.
SMOKE (TASK-151.2, alz 0.2.0, git 2.50.1, `docs/target-facts.md` §18): on a `core.autocrlf=true`
clone of a built repository `alz check` fails on every generated file, files without the generated
mark become collisions so `alz build` refuses to write, and the lock is out of date because the
repo layer's content hash covers CR LF bytes. A `git:` layer cloned on such a machine holds CR LF
files, so its content hash and its copied hook scripts differ from every other machine. A CR LF
`#!` script fails to run. The pilot team (TASK-151) works on Windows.

Options considered:
1. alz keeps a managed block in `.gitattributes` (like the `.gitignore` block) that sets `-text`
   for every file alz reads or writes in the repository.
2. alz requires such a file and `alz check`/`alz doctor` report it missing.
3. alz normalises line ends when it reads, hashes and compares.

## Decision

- Option 1. The build keeps a block at the end of `.gitattributes` with one `-text` line for
  `/.gitattributes`, `/layer.lock`, `/layer.yaml`, each in-repo `path:` layer folder (`/<dir>/**`)
  and each generated path, C-quoted when a path holds anything but ASCII letters, digits, `.`, `_`,
  `-` and `/` (spec §4.3). `alz check` fails when the block is missing or stale. A repository opts
  out by listing `.gitattributes` in `protected_paths`.
- `-text`, not `text eol=lf`: git then converts nothing either way, so the committed bytes, the
  checked-out bytes and the bytes alz hashed are the same on every machine, and binary files in
  skills are safe. `eol=lf` normalises on commit only, so a CR LF file in a working tree would be
  hashed with CR and committed without, and the lock would be out of date in CI.
- alz itself never converts line ends (option 3 rejected): it would change the content hash
  definition, need a text/binary guess, and still leave CR LF hook scripts on teammates' checkouts.
- `git:` and `github:` layers are written to the cache from their commit's blobs (`git2-` entries),
  as pinned `path:` layers already are (`tree2@`). Pinning `core.autocrlf=false` on the clone is
  not enough: it loses to `core.eol=crlf` with an in-tree `text=auto`, and `core.eol=lf` loses to a
  global `core.attributesFile`.
- A copied file that starts with `#!` and holds a carriage return is the warning `line-ends`.

## Consequences

- User-facing (minor bump, 0.3.0): every build adds or keeps a block in `.gitattributes`; `alz
  check` fails on repositories built by 0.2.0 until `alz build` runs once; `alz diff` shows the block.
- Existing Windows clones made before the block keep their CR LF working files until they are
  checked out again; new clones are right. The teammate guide (TASK-151.4) says so.
- Git keeps files as committed: a script saved with CR LF on Windows is no longer repaired by
  `core.autocrlf`; the `line-ends` warning reports it.
- Cache entries are fetched again once under `git2-`; old `git-` entries stay until deleted. A layer
  whose repository uses `eol=crlf`, `text=auto` or LFS attributes gets its blob bytes (LFS pointer
  text), like a pinned `path:` layer.
- An unpinned `path:` layer outside the repository (a hub working tree) keeps that checkout's line
  ends: pin it with `ref:` or give that repository a `-text` line.
- `.git/info/attributes` and a `.gitattributes` in a subfolder still win over the block.
- Work: TASK-151.2.1 (block), TASK-151.2.2 (`git2-` entries), TASK-151.2.3 (warning).
