---
id: decision-47
title: >-
  Project memory lives in a per-client, per-project store outside the repo that
  a committed autoMemoryDirectory names; hooks keep the handoff (TASK-153.1)
date: '2026-11-30T12:00:00Z'
status: accepted
---

## Context

The owner's requirements (2026-11-30, TASK-153): memory and handoff are per project, never per account;
switching Claude accounts or tools loses nothing; the handoff works even when nobody ran /handoff; the
architecture can later take every problem and feature of a design review (2026-11-21) of a cross-tool
memory store: split memory, personal notes leaking, client mixing, secrets, growing context, handoff,
parallel agents colliding, migration with a review inbox, transcript digest, curate and forget. A team of
about eight on Windows uses repositories built by alz; they never run alz, and hooks on native Windows
are unverified (TASK-151.1, TASK-151.6).

Facts (docs/target-facts.md §19, Claude Code 2.1.326, 2026-11-30):
- Claude's auto memory defaults to a folder inside the account folder, so it is per account (SMOKE).
- `autoMemoryDirectory` is honoured from user, project (`.claude/settings.json`), local and `--settings`
  scopes; local beats project beats user; `~/` expands to HOME; a relative value is silently ignored
  (SMOKE). The TASK-44 premise that a committed settings file ignores it is stale.
- With `blockReadsOutsideWorkingDirectories` on, Claude neither loads nor saves memory in a folder that
  repository settings choose (DOCS).
- SessionStart, UserPromptSubmit, StopFailure and SessionEnd fire with session_id, transcript_path and cwd
  (SMOKE); Stop carries last_assistant_message, PreCompact can steer the compaction summary, PostCompact
  carries compact_summary, SessionEnd has a 1.5 s default budget (DOCS). Prompt and agent hooks return
  only a decision and do not run on the session events, so they cannot summarise (DOCS).
- Codex memories live in CODEX_HOME and cannot be moved; Codex SessionStart stdout becomes developer
  context; project hooks need a trusted project and per-hash hook trust; `commandWindows` exists (DOCS).

## Decision

Proposed, for the owner to accept or change.

(a) Local output. A new category of output, off by default and turned on per repository only in the
user config: files no teammate or CI ever sees, ownership recorded in `.git/agent-layerz/local.lock`
(never in layer.lock), kept out of git by a managed block in `.git/info/exclude`, written with the §4.3
ownership and link rules and the §9.4 checks for `.git`, skipped in linked worktrees. Claude's local
territory is `CLAUDE.local.md`; `.claude/settings.local.json` stays protected, because Claude writes
approved rules into it. `alz check` ignores local output; `alz check --local` compares it. Specified now
(spec §4.6), built after the memory slice, because the memory wiring below needs no local file.

(b) Scopes. Project and personal: the project store
`~/.local/share/agent-layerz/memory/<client>/<id>/` on each machine (Claude's auto memory and the
handoff). Project and team: what is committed today, `.claude/agent-memory/`, the board and docs.
Client: the client layer, reached only through review. Personal across projects: the personal layer,
reached only through review (TASK-46). `<client>` is the stack's declaring `kind: client` layer or `_`,
so routing never crosses clients. `<id>` is a new opt-in `memory.id` in the repo manifest, with the
account name rule.

(c) Handoff. A fixed record: frontmatter (session, tool, event, written; never an account) and four
parts (Done, Files touched, Open items, Next step). One file per session in the store's `handoff/`,
plus `latest.md`. Captured by generated command hooks on Stop (every turn, so a crash still leaves a
record), PreCompact, PostCompact (saves the free compaction summary) and SessionEnd; restored by a
SessionStart hook; enriched by the explicit /handoff command. Hooks read only their input and the
current session's transcript, never another session's and never an account folder. No prompt or agent
hook summarises.

(d) Provider port. Build the minimal file store into alz now: it is a folder, Claude's native auto
memory and a few hook scripts, and teammates must not need an extra tool. Define a versioned memory
provider contract, in the style of decision-40, so an external store can later supply the store path,
the restore output and lifecycle verbs (migrate, digest, curate, forget, review); alz keeps the wiring.
Integrating the reviewed external tool now is not recommended: it adds a runtime and a sync service on
every machine, and its hooks would be unverified on Windows.

(e) Secrets. Reuse §9.2's secret scan at every exit from the store: committed agent memory in
`alz check` (TASK-47), promotion into a layer (TASK-46), and later migration, digest and sync. The store
is created with mode 0700 and alz never syncs it.

(f) Windows. The memory wiring is a committed `autoMemoryDirectory`, so it works for teammates with no
hook and no alz (Windows `~/` expansion to be smoke-tested in TASK-151.8). Memory hooks are never locked
and never deny, so a hook that cannot run loses only its capture. AGENTS.md names the store and the
latest handoff, so an agent without hooks still finds them. Hook shell and form follow TASK-151.6.

(g) Extension points: split memory (the store plus Codex SessionStart), personal notes (store outside
the repo; local output; promotion through review), client mixing (the `<client>` segment; doctor,
TASK-45), secrets (scan at every exit), growing context (Claude's 200-line index limit, capped
SessionStart output, later curate), handoff (c), parallel agents (per-session records now; per-worktree
ports and databases later as a provider capability), migration and digest (provider verbs into
`inbox/` with a backup and a ledger; each needs an owner decision to read account folders, which §9.1
forbids today), curate and forget (provider verbs with a backup first).

## Consequences

- Layer format: a new `memory` field in the repo manifest, and `autoMemoryDirectory` becomes a generated
  key that `settings.yaml` may no longer set. Generated output: `.claude/settings.json` gains the key and
  the memory hooks, and AGENTS.md gains one line. Both are user-facing: a minor version and a CHANGELOG
  entry.
- A layer that sets the `blockReadsOutsideWorkingDirectories` floor together with `memory` gets a build
  warning; that person sets the key in user settings instead.
- Memory stays on one machine: nothing syncs it across machines.
- The hook scripts must run without alz, jq or any runtime a teammate may lack.
- TASK-44 is answered by this decision: alz sets the key in the committed project settings, not in a
  local file or an account hook. TASK-45, TASK-46, TASK-47 and TASK-49 keep their scope and gain a
  place in this design.
