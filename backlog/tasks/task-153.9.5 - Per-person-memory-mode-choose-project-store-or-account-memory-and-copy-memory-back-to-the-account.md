---
id: TASK-153.9.5
title: >-
  Per-person memory mode: choose project store or account memory, and copy
  memory back to the account
status: To Do
assignee: []
created_date: '2026-12-01T13:17:00Z'
labels:
  - area:memory
  - area:spec
dependencies: []
parent_task_id: TASK-153.9
ordinal: 294390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The owner (2026-12-01) wants alz to work for both: the project store (memory.id) and Claude's default per-account memory. Claude loads one auto-memory folder per session, so the modes are either-or, switchable without loss, not both at once.

Agreed shape: (1) the repository sets the default through memory.id; a person opts out with one autoMemoryDirectory line in .claude/settings.local.json, which beats the committed project settings (target-facts §19.1, SMOKE). alz never writes that file (spec §4.5): alz memory use account|project prints the exact line to add or remove. (2) alz memory migrate --to account copies store notes back into this repository's key folder of one account folder, with the decision-51 rules (person only, dry run then --apply <plan>, never overwrite, secret scan, provenance, backup). This writes into an account folder, which alz never does today, so it needs its own narrow invariant exception, recorded as an amendment to decision-51 or a new decision and accepted by the owner before it is built. (3) alz doctor and alz ls say which mode is active for this person and why, and in account mode warn that switching Claude accounts loses that memory. Not in scope: live two-way sync (TASK-153.7 provider contract may take it later).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A decision records the per-person mode, the printed settings.local.json line and the account-folder write exception, and the owner accepts it
- [ ] #2 alz memory use account|project prints the exact line to add to or remove from .claude/settings.local.json and writes nothing
- [ ] #3 alz doctor and alz ls report the active memory mode for this person and its source, and warn in account mode that switching accounts loses that memory
- [ ] #4 alz memory migrate --to account copies store notes into one account folder's key folder with the decision-51 rules (person only, dry run then apply, no overwrite, secret scan, backup), and command tests prove each
- [ ] #5 The README and the teammate guide explain both modes and how to switch without losing notes
<!-- AC:END -->
