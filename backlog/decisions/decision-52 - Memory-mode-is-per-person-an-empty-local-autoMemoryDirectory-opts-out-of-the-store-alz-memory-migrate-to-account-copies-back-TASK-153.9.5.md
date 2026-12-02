---
id: decision-52
title: >-
  Memory mode is per person: an empty local autoMemoryDirectory opts out of the
  store; alz memory migrate --to account copies back (TASK-153.9.5)
date: '2026-12-01T15:02:00Z'
status: accepted
---
## Context

The owner asked on 2026-12-01 (TASK-153.9.5) that alz serve both kinds of memory: the project
store that `memory.id` wires (decision-47, spec §7.14) and Claude's default memory, which lives in
each account folder. Claude loads one auto memory folder per session, so the two are a choice per
person, not both at once, and switching must lose nothing.

Today a repository with `memory.id` writes `autoMemoryDirectory` into the committed
`.claude/settings.json`, so every clone uses the store. alz never writes
`.claude/settings.local.json` (§4.5), because Claude writes approved permission rules into it.
Account folders are read for names only (§9.1, the AGENTS.md invariants); decision-51 adds the one
read of note contents and the writes into the store for `alz memory migrate`. alz has never written
into an account folder.

Known facts (docs/target-facts.md §19.1, Claude Code 2.1.326): local settings beat project settings,
which beat user settings; a value must be an absolute path or start with `~/`, and a relative value
is ignored; the default folder is `<account>/projects/<key>/memory/`; with
`blockReadsOutsideWorkingDirectories` on, Claude neither loads nor saves memory in a folder that a
repository-supplied file chooses.

New facts, SMOKE on 2026-12-01, Claude Code 2.1.326: a git repository whose committed
`.claude/settings.json` sets `"autoMemoryDirectory": "~/store/MARK-STORE/"` and whose
`.claude/settings.local.json` is untracked; `env -i` with a throwaway HOME and `CLAUDE_CONFIG_DIR`, no
login, `claude -p "say hi" --output-format stream-json --verbose --max-turns 1`, reading
`memory_paths.auto` in the `init` event. Nothing was written under a real account folder.
- Local `"autoMemoryDirectory": ""` gives the default folder `$CLAUDE_CONFIG_DIR/projects/<key>/memory/`.
  The same file under a second `CLAUDE_CONFIG_DIR` gives that folder's own default. Nothing is
  printed on standard error.
- Local values that are not an absolute or `~/` path (`"default"`, `" "`,
  `"$CLAUDE_CONFIG_DIR/projects/x/memory/"`, `"${CLAUDE_CONFIG_DIR}/projects/x/memory/"`) also give
  the default folder. Claude expands no variable, and an invalid local value falls back to the
  default, not to the project's value.
- Local `null` is ignored; the project's value applies.
- `""` in user settings does not apply; the project's value wins.
- `--settings '{"autoMemoryDirectory": ""}'` gives the default folder.
- Local `"autoMemoryEnabled": false`: no auto memory folder at all (`memory_paths` absent).
- A local absolute path to one account folder's key folder is used whichever account runs, so it
  pins that folder.
- Docs (settings reference, fetched 2026-12-01): the type is "an absolute or `~/`-prefixed directory
  path" and the default is "unset". The fallback for `""` is observed behaviour, not documented.
  Loading and saving notes in the folder were not observed, because that needs a model call.
- Docs (settings page): in a git repository Claude reads `settings.local.json` at the repository
  root, and in a worktree at the main checkout's root. Outside git, when the root is the home
  folder, on Windows, or when the root is not owned by the user, it reads the file beside
  `.claude/settings.json`. Claude keeps a file it creates out of git; a person who creates it by
  hand must do that. A tracked file counts as repository-supplied.

## Decision

Accepted by the owner on 2026-12-02, with every recommendation of TASK-153.9.5's eight questions.

(a) The mode. Each person chooses one of two memory modes for each clone. In *project* mode
Claude's auto memory is the project store; in *account* mode it is Claude's default folder
`<account>/projects/<key>/memory/` of the account Claude runs on. A repository's `memory.id` makes
project mode the default for everyone. Without `memory.id`, account mode is the only mode and none
of this applies.
- The opt-out is one key in the top-level object of `.claude/settings.local.json`, in the folder
  where Claude reads it (above): `"autoMemoryDirectory": ""`. Local settings beat the committed
  value, and the empty value sends Claude to the default folder of whichever account it runs on, so
  the opt-out is per person and stays per account. Removing the key returns to project mode.
- Rejected forms. `null` does nothing, because the project's value wins. A user-level setting
  cannot work, because project settings beat user settings, so there is no opt-out for every
  repository at once. An absolute path to one account's key folder pins that folder and no longer
  follows account switches, so it is not account mode. `autoMemoryEnabled: false` turns memory off.
- A clean per-person opt-out exists, but it rests on observed, undocumented behaviour. Three guards:
  target-facts §19.1 gets the SMOKE rows above; the Claude adapter's verified version range covers
  them, so `alz doctor` warns for a Claude version outside it; and `alz ls --live` shows the folder
  Claude itself reports. If Claude ever stops accepting `""`, the fallback is the documented, pinned
  form `"autoMemoryDirectory": "~/<account folder>/projects/<key>/memory/"` for the resolved account,
  printed with a note that it no longer follows account switches.
- The person keeps the file out of git. A tracked file counts as the repository's: its `""` would
  put every teammate in account mode.
- `alz memory use account|project` prints and writes nothing (§4.5 unchanged). It prints the file's
  path, the key to add or to remove, whether the file already has it, a reminder to keep the file out
  of git, and the command that brings the notes along: `alz memory migrate --to account` before
  switching to account mode, `alz memory migrate` before switching back. It needs `memory.id`;
  without it, it says that Claude already keeps this repository's memory per account and exits 1.
  It reads `.claude/settings.local.json` as untrusted repository content: opened without following
  a link, a regular file of at most 1 MiB, parsed as JSON. When it cannot read the file it names the
  reason and still prints the line. It reads no account folder, so anyone may run it, an agent too.
  Exit 0, 1 without `memory.id`, 2 for a usage error.
- Account mode moves only Claude's auto memory. The store, the handoff (TASK-153.4) and the
  `AGENTS.md` line stay per project.

(b) What `alz doctor` and `alz ls` report.
- One function finds the mode from what alz may read: `memory.id`, the repository's
  `.claude/settings.local.json` read as above, and whether this shell sets
  `CLAUDE_CODE_DISABLE_AUTO_MEMORY=1`. It never reads user or managed settings (user settings lie in an
  account folder) or `--settings`, so the result is what the repository decides for this clone. The
  results:
  - `project (memory.id)`: the local file sets no `autoMemoryDirectory`, or sets the store's path;
  - `account (.claude/settings.local.json)`: the local value is empty or not an absolute or `~/`
    path, with the folder `<account>/projects/<key>/memory/` of the account that
    `alz account which` resolves for `claude`, and that account's source;
  - `other folder <path> (.claude/settings.local.json)`: any other absolute or `~/` path, including
    a pinned account folder;
  - `off (.claude/settings.local.json)` for `"autoMemoryEnabled": false`, and
    `off (CLAUDE_CODE_DISABLE_AUTO_MEMORY in this shell)`;
  - `unknown (<reason>)`: the local file cannot be read.
- `alz doctor`, after the `memory store:` line: `memory mode: <mode> (<source>)`. In account mode it
  adds `warning: memory mode is account: Claude keeps this repository's memory in the folder of the
  account it runs on, so switching accounts starts from that account's notes; alz memory use
  project`. When `.claude/settings.local.json` is tracked by git and sets either key:
  `warning: .claude/settings.local.json is tracked by git, so its memory setting applies to every
  clone`. Neither line is a problem or changes the exit code, and neither needs a diagnostic code.
- `alz ls`: the `memory` section gets a second row, `mode`, with the same text, so it reads
  `memory (2)`, followed by the same account-mode warning. `alz ls --live` also prints the folder
  Claude reports (`memory_paths.auto`) and warns when it differs from the mode alz found, for
  example because of a user or managed setting that alz does not read.
- In account mode, `alz build` and `alz doctor` do not give `memory-migrate`: the account folder holds
  the live memory, so the warning would always appear. Instead doctor notes
  `note: <n> notes in the project store are not in <folder>; run alz memory migrate --to account`,
  from the names in the store and in the resolved account's key folder, two listings §9.1 already
  allows. So `alz build` reads `.claude/settings.local.json` too, for this warning only.

(c) `alz memory migrate --to account`.
- Usage: `alz memory migrate [--to project|account] [--account <name>] [--apply <plan>]`. The default
  is `--to project`, which is decision-51's command. `--account` is accepted only with
  `--to account`.
- Target: one account folder. It is `--account <name>` (the account name rule, `default` for the
  default account), else the one `alz account which` resolves for `claude`. It must exist (only
  `alz account init` creates account folders), must not be a blocked folder, compared by real path
  (TASK-153.9.3 N2), and must be one that `alz doctor` counts. The dry run prints the folder and its
  source, the key, and the real path of the key folder when that differs. For another account, run
  it again with `--account`.
- decision-51 (b)'s rules, mirrored:
  - Person only: checked as `alz account allow` checks it, before any file system call, the dry run
    included. There is no `--yes`.
  - Dry run, then `--apply <plan>`. The digest also covers the direction and the target folder's
    real path, so a plan for one account never applies to another.
  - Sources: the store's notes, meaning regular files directly in the store that pass the note name
    rule, never `handoff/`, `inbox/` or `.alz/`. They are opened without following a link, at most
    1 MiB each.
  - Target snapshot: the names and bytes of the `*.md` files in the account's key folder.
    decision-51 (c) already allows that read.
  - Copy, same, keep both and skip, as in §7.14 "The plan". The store's index lines merge into the
    account's `MEMORY.md`.
  - Secret scan: every store note and the account's `MEMORY.md` are scanned. A finding skips that
    note, or the index merge, and the run exits 1. A copy out of the store is an exit from it
    (decision-47 (e)).
  - Provenance as decision-51 (b), with `alz_migrated_from` the store note's path written from `~/`.
  - A second run plans nothing. It never deletes, renames or changes a store file.
- Round trips. A note and the same note with only the provenance keys alz added count as the same,
  in both directions. This refines decision-51 (b)'s *same*, and the core of TASK-153.9.1 gains it as
  a law: `same(with_provenance(n, from, sha256(n)), n)`. So project to account to project, with no
  edits in between, plans nothing. A note edited since it was copied is kept both ways: never lost,
  never overwritten.
- The backup is not in the account folder. It goes to `<store>.alz/backup/<UTC time>-to-account/`
  (mode `0700`). It holds the account's `MEMORY.md` from before the merge (only when the scan found
  nothing in it) and `ledger.txt`, which lists each file the run created in the account folder, by
  real path. Undoing a run means restoring that `MEMORY.md` and removing the listed files. Why here:
  - a backup in the account folder would widen the new write exception and leave alz files where
    neither Claude nor the person expects them;
  - the state folder would be a new place to write outside the repository;
  - the store's `.alz/` folder is already where alz writes for this project. It is never in a
    repository (refused by real path), and no exit from the store reads `.alz/`.
  The cost: the account's index for this project, already scanned, is copied into the store's
  `.alz/`.
- Writes. They happen under the store's lock `<store>.alz/lock`; there is no lock file in the
  account folder.
  - Missing `projects/`, `projects/<key>/` and `memory/` below the account folder are created with
    mode `0700`.
  - Each new note is created with mode `0600`, only if no file of that name exists and without
    following a link. A file that appeared since the plan stops the run, which lists what it did
    so far.
  - `MEMORY.md` is replaced through a temporary file in the same folder and a rename, after checking
    that its bytes are still those the plan read. An index that is a link or not a regular file is
    never replaced; the plan lists it as skipped.
  - The dry run says to close this repository's Claude sessions on that account first, because
    Claude writes the same index.
- Output and exit codes follow §7.14 "Output". The first line is
  `memory migrate --to account: <folder> (dry run)` or `memory migrate --to account: <folder>`.

(d) The invariant exception, worded narrowly.

For §9.1, the sentence "The only writes there are the planned ones of `alz account init`, listed
below." becomes "The only writes there are the planned ones of `alz account init` and
`alz memory migrate --to account`, listed below." And "Writes outside the repo and the cache"
gains:

"- Planned (TASK-153.9.5, decision-52), the one write into an account folder:
`alz memory migrate --to account`, run by a person at a terminal outside an agent session, writes
only in `<account>/projects/<key>/memory/` of one account folder that `alz doctor` counts (the one
`alz account which` resolves for `claude`, or `--account <name>`), for this repository's key only.
It creates that folder and its missing parents below the account folder with mode `0700`, creates
each new note named `*.md` with mode `0600` only if no file of that name exists, and replaces only
`MEMORY.md`, through a temporary file in that folder and a rename, after a backup in the project
store (§7.14). It opens every folder and file there without following a link, refuses a folder whose
real path does not lie in an account folder, and never deletes, renames or changes any other file
in an account folder. Its reads there are those of `alz memory migrate` above, in that one folder."

For AGENTS.md (`.layer/instructions/50-repo.md`, then `mise run alz:build`), the invariant bullet as
it reads with decision-51 (c) and this decision:

"- Every write and delete goes through the repository-root capability. Outside the repo, alz writes
only: the layer cache (`~/.cache/agent-layerz`); `${XDG_STATE_HOME:-~/.local/state}/agent-layerz/allowed.yaml`
with its lock and temporary file, which only `alz account allow` writes, through the state-directory
capability of `alz-io` (that file never lies inside the repo, an account folder or a git work tree
or, for a linked `allowed.yaml`, the directory of its real path, which passes the same checks;
missing parent folders are created with mode 0700); the project store, which only
`alz memory migrate` writes, through its store capability; and one account folder's
`projects/<key>/memory/`, which only `alz memory migrate --to account` writes, through its
account-memory capability. Account folders are read for names only, with two exceptions, both run by a person at a
terminal: `alz memory migrate` reads the `*.md` notes in this repository's `projects/<key>/memory/`
(decision-51), and `alz memory migrate --to account` creates notes there in one account folder and
replaces only its `MEMORY.md`, never following a link, after a backup in the project store
(decision-52)."

(e) Out of scope:
- live two-way sync (the provider contract, TASK-153.7, may take it later);
- both modes at once;
- a mode for every repository at once, because no user setting beats the committed one;
- alz writing `.claude/settings.local.json`;
- Codex, whose memories cannot be moved (§19.3);
- deleting notes on either side after a copy;
- several accounts in one run.

## Consequences

- User-facing changes: a new command `alz memory use`; new `--to` and `--account` options for
  `alz memory migrate`; new lines in `alz doctor`; a second row in `alz ls`'s `memory` section, which
  changes that output; new files in an account folder and in the store's `.alz/`. No change to the
  layer format or to generated output. It needs a minor version (the one after TASK-153.9.3's, or
  the same one if they ship together) and a CHANGELOG entry.
- This is the first write into an account folder. §9.1, the AGENTS.md invariant and the
  threat-model skill (`.layer/skills/threat-model`: the account-folder row and checklist item 1)
  change in the building PR. The security reviewer reviews it before merge.
- Spec: §7.14 gains "Memory mode" and "Moving memory back to an account", §10 gets the new rows and
  §10.3 the doctor and ls lines. Target-facts §19.1 gets the SMOKE rows from the Context, and
  the `memory_paths` row is corrected: with auto memory off the key is absent, not null.
- The core's *same* relation widens (the round-trip law), which changes the core built in
  TASK-153.9.1.
- The opt-out depends on undocumented Claude behaviour. A Claude release could change it; the
  verified range and `alz ls --live` show that, and the pinned form is the fallback.
- A tracked `settings.local.json` can switch every clone to account mode and silence
  `memory-migrate`. That only affects warnings, and doctor names the tracked file.
- It builds on TASK-153.9.3: the person check, the reader, the store writer and the N1 and N2
  fixes. The building tasks come after it.
- A teammate who never runs alz switches by hand: they add the line, and copy the store's notes into
  the account's key folder without overwriting anything (README, teammate guide).
