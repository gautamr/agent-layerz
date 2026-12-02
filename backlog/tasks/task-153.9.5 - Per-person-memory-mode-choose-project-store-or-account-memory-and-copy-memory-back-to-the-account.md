---
id: TASK-153.9.5
title: >-
  Per-person memory mode: choose project store or account memory, and copy
  memory back to the account
status: To Do
assignee: []
created_date: '2026-12-01T13:17:00Z'
updated_date: '2026-12-02T01:06:00Z'
labels:
  - area:memory
  - area:spec
dependencies: []
references:
  - decision-52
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
- [x] #1 A decision records the per-person mode, the printed settings.local.json line and the account-folder write exception, and the owner accepts it
- [ ] #2 alz memory use account|project prints the exact line to add to or remove from .claude/settings.local.json and writes nothing
- [ ] #3 alz doctor and alz ls report the active memory mode for this person and its source, and warn in account mode that switching accounts loses that memory
- [ ] #4 alz memory migrate --to account copies store notes into one account folder's key folder with the decision-51 rules (person only, dry run then apply, no overwrite, secret scan, backup), and command tests prove each
- [ ] #5 The README and the teammate guide explain both modes and how to switch without losing notes
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-02 owner: accepted decision-52 with every recommendation (1 the empty autoMemoryDirectory opt-out with three safeguards; 2 backup in <store>.alz/backup/<UTC time>-to-account/; 3 replace the account MEMORY.md through a rename after the backup, only if unchanged and not a link; 4 widen same for round trips, a new core law; 5 drop memory-migrate in account mode, doctor notes the reverse; 6 alz memory migrate --to account [--account <name>], one account per run; 7 doctor warns on a tracked settings.local.json with a memory key; 8 four subtasks).
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-01T15:04:00Z

---

decision-52 (proposed) holds the per-person memory mode, the printed settings.local.json line and the account-folder write exception, with exact §9.1 and AGENTS.md wording. Nothing gets built until the owner accepts it. Questions, each with my recommendation:

1. The opt-out line. Is `"autoMemoryDirectory": ""` in `.claude/settings.local.json` acceptable as the way out of the store? On 2026-12-01, with Claude Code 2.1.326, I ran Claude against a test folder: it then uses the default folder of whichever account is running, so the setting is per person and follows account switches. The docs do not describe this, though. `null` and user-level settings do not work. Recommend: yes, with three safeguards: target-facts rows, the adapter's verified version range, and `alz ls --live` showing the folder Claude reports. If Claude ever drops this, the fallback is the documented pinned form, the absolute path to one account's key folder, which no longer follows account switches.
2. The backup for `--to account`. Recommend `<store>.alz/backup/<UTC time>-to-account/`, holding the account's old `MEMORY.md` (secret-scanned first) and a ledger. Rejected: inside the account folder, because it widens the new write exception and leaves alz files where nobody expects them. Also rejected: the state folder, which would be a new place to write outside the repository.
3. `MEMORY.md` in the account folder. Recommend: replace it through a temporary file and a rename, after the backup, and only if its bytes still match what the dry run read. Never replace one that is a link. Alternative: only create it when it is missing, and print the index lines for the person to add by hand.
4. Round trips. Recommend widening decision-51's "same" so that a note and the same note plus only alz's provenance keys count as one, in both directions. This changes the core built in TASK-153.9.1 and adds a law. Without it, project to account to project with no edits would duplicate every note.
5. The `memory-migrate` warning in account mode. Recommend dropping it there in build and doctor, because it would always appear. Doctor would instead note the store's notes that the active account folder lacks, and suggest `alz memory migrate --to account`. As a result, `alz build` also reads `.claude/settings.local.json`, for that warning only.
6. Which account, and the command form. Recommend `alz memory migrate --to account [--account <name>] [--apply <plan>]`, with `--to project` as the default. The account is the one `alz account which` resolves for claude, unless `--account` names another. One account per run. It refuses a folder that does not exist, the blocked folder, or a folder doctor does not count. The plan's digest covers the direction and the target's real path.
7. A tracked `settings.local.json`. Recommend that doctor warns when the file is tracked by git and sets a memory key, because then that setting applies to every clone.
8. The task split. Recommend that, on acceptance, TASK-153.9.5 becomes four subtasks, each one PR, all after TASK-153.9.3:
   - target-facts rows plus the core work (mode, reverse plan, round-trip law);
   - `alz memory use` plus the doctor and ls mode lines;
   - the `--to account` writer with the exception text in §9.1, AGENTS.md and the threat-model skill, plus the CHANGELOG, with a security review;
   - the README and the teammate guide.

Blocked until the owner answers: AC #1, and the building work behind ACs #2 to #5.

---
<!-- COMMENTS:END -->
