---
id: TASK-153.1
title: 'Spike: the memory and continuity architecture, with its extension points'
status: Done
assignee:
  - '@architect'
created_date: '2026-11-30T11:48:00Z'
updated_date: '2026-11-30T12:43:00Z'
labels:
  - area:spec
  - area:memory
  - spike
milestone: m-10
dependencies: []
parent_task_id: TASK-153
priority: high
ordinal: 271390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Design before code. Verify the target facts first (verify-target-fact skill):
- Where autoMemoryDirectory may be set and is honoured (user, local, project; the checked-in settings.json is said to ignore it).
- Which hook events exist and what their input carries (SessionStart, SessionEnd, PreCompact, Stop, transcript_path). Can a hook write a handoff without a model call, and can a prompt or agent hook summarise?
- How Codex can load the same context.

Then design:
(a) A new category of output alz does not have today: local, uncommitted, per-machine files such as .claude/settings.local.json and entries in .git/info/exclude. It must keep every invariant: writes only below the repo root, deterministic, and never overwriting a file alz did not generate.
(b) Memory scopes mapped onto alz's layer kinds (personal, client or org, team, project), with routing that never crosses clients.
(c) Seamless handoff: automatic capture at session end and compaction, a fallback in which the next session recovers from the previous transcript, an explicit /handoff for a richer record, and a fixed record format.
(d) A memory-provider port, so the store can be built in or come from an external tool through a contract, the way adapters work (decision-40). Recommend whether to build or to integrate.
(e) Secrets: reuse the leak guard and secret scan.
(f) How Windows teammates fare: hooks on Windows (TASK-151.6).
(g) Where each of the review's seven problems and its migrate, digest and curate features plugs in later.

Record a proposed decision; the owner decides.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 docs/target-facts.md has rows, with their level, for autoMemoryDirectory's scopes and for the session hook events and inputs used
- [x] #2 A proposed decision with the options and a recommendation for (a) to (g), and the follow-up tasks listed
- [x] #3 The spec draft for the local-output category and the memory section is in the same PR as the decision
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30 (@architect) batch 1, Claude facts. Claude Code 2.1.326, macOS. Method: env -i, fake HOME and CLAUDE_CONFIG_DIR under the session scratchpad, claude -p --output-format stream-json --verbose --max-turns 1 with no login; read memory_paths.auto from the init event and hook stdin logged to files. No git fixture (the worktree guard refuses git outside the worktree), so every SMOKE folder is a non-git folder.
- autoMemoryDirectory: honoured from user settings, project .claude/settings.json, .claude/settings.local.json and --settings (SMOKE). The TASK-44 premise that a committed settings.json ignores it is stale: docs now say any scope, from project and local files under the same trust rule as hooks (DOCS).
- Precedence: local beats project beats user (SMOKE). ~/ expands to HOME (SMOKE). A relative value is ignored silently and the default path applies (SMOKE). A missing folder is still reported (SMOKE). autoMemoryEnabled false removes the auto path (SMOKE).
- With permissions.blockReadsOutsideWorkingDirectories true, a repository-supplied folder is still reported by init, but docs say nothing is loaded from or saved to it (DOCS; load needs a model call). blockWritesOutsideWorkingDirectories refuses writes there too (DOCS).
- Default folder: CLAUDE_CONFIG_DIR/projects/<path key>/memory/, so per account (SMOKE).
- CLAUDE.local.md at the root loads as memory_type Local (SMOKE, InstructionsLoaded). An @~/ import from a project CLAUDE.md did not load in -p without approval (SMOKE); interactive sessions ask once (DOCS).
- Hooks in a no-login -p run: SessionStart (source startup), UserPromptSubmit (prompt), StopFailure (error, last_assistant_message), SessionEnd (reason other), each with session_id, transcript_path, cwd (SMOKE). The transcript exists at SessionEnd, inside the account folder (SMOKE). SessionStart stdout is captured (SMOKE) and added to context (DOCS).
- Stop (last_assistant_message), PreCompact (trigger; stdout steers the summary), PostCompact (compact_summary), SessionEnd 1.5 s default budget up to 60 s per hook timeout: DOCS (need a model turn or compaction).
- prompt and agent hooks return only ok and reason and do not run on SessionStart, SessionEnd, PreCompact or PostCompact, so they cannot write a summary (DOCS).
- Windows: shell-form hooks run in Git Bash, or PowerShell when Git Bash is missing; exec form (args) spawns an .exe directly (DOCS).

2026-11-30 (@architect) batch 2, Codex facts, DOCS only (learn.chatgpt.com docs/hooks, docs/agent-configuration/agents-md, docs/config-file/config-reference and config-advanced, docs/customization/memories, fetched 2026-11-30; installed codex-cli 0.172.0, not run).
- Codex memories: off by default (features.memories), stored under CODEX_HOME (memories/ or memories_v2/), generated state, no setting to move them. So they are per account and cannot be pointed at a project store.
- AGENTS.md chain: one file per directory (AGENTS.override.md, then AGENTS.md, then fallback names), global file in CODEX_HOME. A local file next to the generated AGENTS.md cannot add to it; an AGENTS.override.md would replace it.
- Hooks: SessionStart (source startup, resume, clear, compact, fork; plain stdout or additionalContext becomes developer context, default limit about 2500 tokens per hook, additionalContextLimit raises it), SessionEnd (reason always other; 1 s default, at most 3 s; runs on normal close, archive, or 30 min idle), PreCompact, PostCompact, Stop, UserPromptSubmit; transcript_path is given but its format is not a stable interface. command and mcp_tool handlers only; prompt and agent are skipped. commandWindows (command_windows in TOML) is a Windows-only command override.
- Project hooks (.codex/hooks.json) and project config load only in a trusted project, and every non-managed hook must be reviewed and trusted by hash through /hooks; changed hooks are skipped until trusted again.
- Writes outside the workspace need sandbox_workspace_write.writable_roots; developer_instructions adds text to the session.
So Codex can load the same context through a SessionStart hook that prints the same files, or through a pointer in AGENTS.md that the model follows; its native memories stay per account.

2026-11-30 (@architect) batch 3, outcome. decision-47 created as proposed; its body is drafted for the coordinator to fill (scratchpad drafts/decision-47-body.md). My worktree was removed while it was still clean, so nothing is in a branch yet: the target-facts §19 rows (drafts/target-facts-section-19.md) and the spec draft for §4.6 local output and §7.14 project memory with planned coverage rows (drafts/spec-draft-4.6-and-7.14.md) are files in the session scratchpad, to be applied on the task branch. Not checked: no AC is ticked, because the drafts are not in the repository yet. target-facts §18 is claimed by two pending branches (line ends TASK-151.2.1, Windows rows TASK-151.1), so the new section is numbered 19. Recommendation in short: a committed autoMemoryDirectory with a ~/ path names a per-client, per-project store outside the repo; generated command hooks keep a fixed four-part handoff per session; build the minimal store into alz behind a provider contract; reuse the secret scan at every exit from the store; local output is specified but not needed for the memory slice.

Follow-ups filed: TASK-153.2 (local output), 153.3 (store and wiring), 153.4 (handoff hooks), 153.5 (smoke), 153.6 (Codex), 153.7 (provider contract and verbs); Windows ~/ expansion added to TASK-151.8; TASK-44 annotated. Spec draft, target-facts §19 and coverage rows on branch docs/memory-continuity.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-11-30T12:01:00Z

---

Owner questions for decision-47 (proposed): 1) accept a committed autoMemoryDirectory (~/.local/share/agent-layerz/memory/<client>/<id>/) as the wiring, given it is ignored when a layer sets the blockReadsOutsideWorkingDirectories floor? 2) a new opt-in memory.id in the repo manifest (layer format change, minor version)? 3) may later migrate and digest read account folders (memory folders and transcripts), which spec 9.1 forbids today? 4) the hook script runtime: bash only (Git Bash), or bash plus PowerShell through commandWindows or shell (waits on TASK-151.6)? 5) build local output (spec 4.6) now or only when a feature needs it? Recommendation: yes, yes, decide later per feature, bash plus PowerShell, later.

---

author: @owner
created: 2026-11-30T12:14:00Z

---

Owner accepted decision-47 on 2026-11-30 ("go ahead") with every recommendation: a committed autoMemoryDirectory, accepting the read-blocking floor caveat; a new memory.id field as a minor version; reading account folders for migrate and digest decided per feature; hook scripts in bash and PowerShell; local output specified now and built later.

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Spike done: decision-47 (accepted) and spec §4.6 and §7.14 (planned), with target facts §19, merged in #71. Key fact: autoMemoryDirectory is honoured from the committed .claude/settings.json, so project memory needs no hooks and no alz on a teammate's machine. Follow-ups TASK-153.2 to 153.7.
<!-- SECTION:FINAL_SUMMARY:END -->
