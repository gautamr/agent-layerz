---
id: decision-51
title: >-
  Existing Claude memory moves into the project store only by alz memory
  migrate, run by a person, reading one key folder (TASK-153.9)
date: '2026-12-01T03:27:00Z'
status: accepted
---
## Context

The owner asked on 2026-12-01 (TASK-153.9) how an existing developer moves their memory. Once a
repository sets `memory.id`, Claude reads auto memory only from the project store
`~/.local/share/agent-layerz/memory/<client>/<id>/` (decision-47, spec §7.14). What the developer
built up before stays in each account folder, at `<account>/projects/<key>/memory/`, where it is
no longer loaded: not lost, but silently ignored. Each account folder can hold its own copy for the
same repository, and on some machines `projects/` is a link shared by several account folders.
Teammates who never run alz get the committed `autoMemoryDirectory` too, so they need a manual way.

Facts (docs/target-facts.md §19.1, Claude Code 2.1.326, SMOKE on 2026-12-01):
- The key is the main worktree's root path, for a subfolder and a linked worktree too. Every
  character other than an ASCII letter or digit becomes `-`, case kept, so the key is not
  one-to-one (`/x/my.repo` and `/x/my-repo` share one). A key over 200 characters is cut to 200
  and gets `-<hash>`, a hash alz does not reproduce. `CLAUDE_CODE_PROJECT_DIR_NAME` renames the
  key (DOCS).
- `MEMORY.md` is the index Claude loads (first 200 lines or 25 KB); topic files load on demand.

Today spec §9.1 and the AGENTS.md invariants allow only name reads in an account folder, from a
fixed list that does not include `projects/`, and writes outside the repository only to the layer
cache and `allowed.yaml`. decision-47 (g) placed migration in `inbox/` with a backup and a ledger,
and said each verb that reads account folders needs its own owner decision. The owner's rule for
`alz account allow` (TASK-50.11): only a person at a terminal, outside an agent session, with no
`--yes`.

## Decision

Accepted by the owner on 2026-12-01, with every recommendation of TASK-153.9's nine questions.

(a) Detection, by names only. With `memory` set, `alz doctor` and `alz build` (never `alz check`,
which the Stop hook runs) list the names in `<account>/projects/<key>/memory/` of each Claude
account folder and the names in the store, and warn once per account folder that holds `*.md`
names the store lacks, saying to run `alz memory migrate`. Code `memory-migrate`, a warning that is
not a doctor problem. This adds one listing to §9.1's name reads; no file in an account folder is
opened, so the invariant "account folders are read for names only" holds for both commands.

(b) `alz memory migrate [--apply <plan>]`.
- Who: a person at a terminal outside an agent session, checked as `alz account allow` checks it
  (the six markers, standard input and standard error one terminal), before any file system call,
  for the dry run too, because both read note contents. No `--yes`.
- Dry run first: without `--apply` it plans and prints every note it would copy, keep under
  another name, skip (with the reason) and the `MEMORY.md` lines it would add, ending with
  `to apply: alz memory migrate --apply <plan>`, where `<plan>` is 12 hex digits of the SHA-256 of
  the plan. `--apply` plans again and applies only when the digest matches, so it applies exactly
  what the person saw; a changed source or store refuses with the new plan printed. No state file.
- Sources: the account folders `alz doctor` counts (`CLAUDE_CONFIG_DIR` when set and absolute,
  `~/.claude`, every `~/.claude-*` except the blocked folders), which include every folder that
  `alz account which` can resolve. The memory folder path may pass through links, such as a
  linked `projects/`, but its real path must lie in an account folder; folders with the same real
  path are read once, listed under the first name in that order. Codex is out of scope: its
  memories cannot be moved (target-facts §19.3).
- Notes: only regular files named `*.md` directly in the folder, opened without following a link,
  at most 1 MiB each. A link, a subfolder, any other name or a larger file is listed as skipped,
  never read.
- Copy rules: never overwrite a store file, except `MEMORY.md`, which is merged. A note whose
  content matches a store file of the same name, or another source's note, is kept once. A name
  clash with different content keeps both: the migrated note goes to
  `<stem>.alz-<first 8 hex of its SHA-256>.md`, reported, and the merged index gets one line for
  it. `MEMORY.md`: the store's lines in their order, then each source's lines that are not already
  there (trailing white space ignored; blank lines never doubled), sources in folder order.
- Provenance: each copied note gets two keys at the top of its frontmatter, or a new frontmatter
  when it has none: `alz_migrated_from` (the source path written from `~/`) and
  `alz_source_sha256`. Notes already carrying `alz_source_sha256` are copied unchanged. A store
  note counts as the same as a source note when its bytes or its recorded hash match.
- Backup: before the first write, the store's `MEMORY.md` and a ledger of what the run adds go to
  `<store>.alz/backup/<UTC time>/` inside the store, so undoing a run is restoring one file and
  removing the listed ones. Never in a repository.
- Idempotence: a second run plans nothing, writes nothing and takes no backup.
- Never deletes, renames or edits anything in an account folder.
- It needs `memory.id` in the manifest, resolves the stack without fetching (a cache miss says to
  run `alz build`), and can run before the build that writes `autoMemoryDirectory`.
- A key over 200 characters, or none computable, refuses and names the manual procedure.

(c) The invariant exception, worded narrowly for §9.1 and AGENTS.md: "`alz memory migrate` alone
opens and reads the regular `*.md` files directly inside `<account>/projects/<key>/memory/`, for
this repository's key only, in the account folders `alz doctor` counts, without following a link
at the last component; and writes only inside this repository's project store, through one
writer (`alz-io`'s store capability), creating missing folders with mode 0700 and files with mode
0600, refusing a store whose real path lies in a repository, an account folder or a git work
tree." Secrets: the §9.2 built-in secret scan runs on every source note; a finding skips that note
(named with the rule, never the text), the rest proceeds and the run exits 1. A copy between two
private folders of one person adds little exposure, but the store is shared by every account and
is the source of later exits (TASK-46, TASK-47), so a finding never enters it.

(d) Provider contract (TASK-153.7). `migrate` is the contract's first verb. Planning is pure in
`alz-core`: from the sources (names, bytes, folder) and a store snapshot it returns a plan; the
built-in file provider applies it. An external provider later receives the same read sources and
plan and applies them its own way; alz keeps the account-folder read, so the exception never
extends to a provider. This refines decision-47 (g) for Claude auto memory: it goes into the
store root, where Claude loads it, not `inbox/`, because it is already this person's memory of
this project; `inbox/` stays for the digest of transcripts.

(e) Until it is built, the README's Project memory section says, for a repository with existing
memory: before the first build with `memory.id`, copy each
`<account>/projects/<key>/memory/*.md` into the store by hand without overwriting, rename a
clash, merge the `MEMORY.md` lines, and keep the originals.

## Consequences

- User-facing: a new command, a new warning `memory-migrate` in `alz doctor` and `alz build`, and
  new files in the store. No layer format or generated-output change. A minor version and a
  CHANGELOG entry.
- §9.1, §7.14 and the AGENTS.md invariants gain the exception and the name read; `alz build`
  reads the store's names, so §7.14's "alz never reads the store during a build" changes to "reads
  only its names".
- The provenance names the account folder; it stays on the machine, and a promotion out of the
  store (TASK-46) drops it.
- Repositories whose paths share a key (the key is not one-to-one) share the migrated memory, as
  they already shared it in Claude.
- Teammates who never run alz migrate by hand (e), Windows paths included.
