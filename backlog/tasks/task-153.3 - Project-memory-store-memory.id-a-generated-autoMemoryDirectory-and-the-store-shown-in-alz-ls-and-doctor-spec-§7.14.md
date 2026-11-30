---
id: TASK-153.3
title: >-
  Project memory store: memory.id, a generated autoMemoryDirectory, and the
  store shown in alz ls and doctor (spec §7.14)
status: Done
assignee:
  - '@implementer'
created_date: '2026-11-30T12:14:00Z'
updated_date: '2026-11-30T13:41:00Z'
labels:
  - area:spec
  - area:memory
milestone: m-10
dependencies: []
parent_task_id: TASK-153
priority: high
ordinal: 280390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-47 (b), (d), (e) and (f). A new opt-in memory.id in the repository manifest. alz writes autoMemoryDirectory = ~/.local/share/agent-layerz/memory/<client>/<id>/ into the committed .claude/settings.json; settings.yaml may no longer set that key. A build warning when a layer also sets blockReadsOutsideWorkingDirectories. One line in AGENTS.md names the store and the latest handoff. alz ls and alz doctor show the store. This is a minor version.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A repository with memory.id builds the key and the AGENTS.md line, and two account folders resolve to the same store, proved by a command test
- [x] #2 Without memory.id every golden tree is byte-identical
- [x] #3 The floor warning and the settings.yaml refusal have tests
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Implemented in the worktree branch, commits 6884299 and 96724f9 (mise run rust:check, rust:ci and alz:check --skip-identity pass; 85 test suites ok, none failed). Built: memory.id (core MemoryId over the account name rule, manifest 'memory' section), MemoryStore path ~/.local/share/agent-layerz/memory/<client>/<id>/, the Claude adapter's autoMemoryDirectory (Context.memory_directory in alz-adapter), autoMemoryDirectory as a Claude first-class key (settings.yaml refusal, with or without memory; its typed row left the typed-key table: 146 rows), the claude-memory warning, the AGENTS.md section, the ls and doctor lines, golden trees for fixtures/41-project-memory, spec §5.2/§7.9/§7.14/§8.0/§8.1/§10.1/§10.3, coverage rows, CHANGELOG, README.

SPEC-SILENT CHOICES for the owner to confirm or change (each is written into the spec as built): (1) <client> when several qualifying client layers exist: the build fails with new error code 'memory' at layer.yaml naming them. The spec gave no rule; failing closed avoids routing across clients. 'Qualifying' = a layer after the first, kind client, private or confidential, outside the repository (the §7.13 declare rule, whether or not it declares an account). (2) AGENTS.md line: a '## Project memory' heading plus one line, before the Commits section (which stays last): 'Project memory is kept outside this repository, in `<store>`; the latest handoff is `<store>handoff/latest.md`.' The spec said only 'one line that names the store and its handoff/latest.md'; the heading is my addition. The path has a trailing slash. (3) Warning code 'claude-memory' (the Claude adapter's own code), one warning per layer that sets block_reads_outside, placed at that layer's permissions.yaml. (4) memory.id is required inside a 'memory' mapping; 'memory:' with nothing counts as absent. (5) alz ls prints a seventh section 'memory (1)' with a line 'store' and the path, only when memory is set; alz doctor prints 'memory store: <path> (exists | not created yet | HOME is not an absolute path...)' or a warning when it is not a folder, never a problem. (6) The settings.yaml refusal reuses the first-class key error: 'claude.autoMemoryDirectory' is set through memory.id in the repo manifest; the spec said 'the error of §7.9 for generated keys', which §7.9 does not name. (7) docs/target-facts.md §14 count line changed from 147 to 146 rows because the refused key has no type row; the autoMemoryDirectory fact row stays.

LEFT OPEN: the Codex wiring (TASK-153.6), the handoff (TASK-153.4), local output (TASK-153.2), store creation with mode 0700 and the secret scans stay planned. Windows '~/' expansion of autoMemoryDirectory is still UNVERIFIED (TASK-151.8). The build never creates the store; Claude creates it on first use.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @owner
created: 2026-11-30T13:41:00Z

---

Owner confirmed all six spec-silent choices on 2026-11-30 and approved the merge of #74.

---
<!-- COMMENTS:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
memory.id in the repository manifest makes alz write autoMemoryDirectory = ~/.local/share/agent-layerz/memory/<client>/<id>/ into the committed .claude/settings.json, so Claude memory follows the project, not the account. AGENTS.md names the store and the latest handoff, and alz ls and doctor show it. Without memory.id the output is byte-identical. Merged in #74 (2530 tests passed; a test proves two account folders resolve to the same store). Open: Windows ~/ expansion (TASK-151.8), handoff hooks (153.4), Codex (153.6).
<!-- SECTION:FINAL_SUMMARY:END -->
