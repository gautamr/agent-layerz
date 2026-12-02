---
id: TASK-153.9.5.2
title: alz memory use account|project and the memory mode in alz doctor and alz ls
status: To Do
assignee: []
created_date: '2026-12-02T01:06:00Z'
updated_date: '2026-12-02T01:40:00Z'
labels:
  - area:memory
dependencies: []
parent_task_id: TASK-153.9.5
ordinal: 296390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
decision-52 (a), (b), points 5 and 7. alz memory use prints the exact .claude/settings.local.json line to add or remove and writes nothing. doctor and ls show 'memory mode: <mode> (<source>)'; account mode warns that switching accounts loses that memory, drops memory-migrate and notes the store's notes the active account lacks; doctor warns when a tracked settings.local.json sets a memory key. build reads settings.local.json for that warning only.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz memory use prints the line and writes nothing; doctor and ls report the mode and its source with the account-mode warnings; doctor warns on a tracked settings.local.json with a memory key; command tests prove each
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-02 (@implementer, from the review of TASK-153.9.5.1) Decide how the settings reader maps an autoMemoryDirectory or autoMemoryEnabled value that is present but neither a string nor a bool (a number, an object, an array): the core takes DirectoryValue::parse(&str) and Option<bool>, so the reader must choose. Not observed on Claude Code 2.1.326; either smoke it (scratch HOME, env -i, as target-facts §19.0) or treat a value of the wrong type as unusable for the directory and as unset for the switch, say so in the spec, and have alz memory use and alz doctor report that the file has an unreadable value. Also: the Windows forms are classified unusable in the core (POSIX only).
<!-- SECTION:NOTES:END -->
