---
id: TASK-153.3
title: >-
  Project memory store: memory.id, a generated autoMemoryDirectory, and the
  store shown in alz ls and doctor (spec §7.14)
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-30T12:14:00Z'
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
- [ ] #1 A repository with memory.id builds the key and the AGENTS.md line, and two account folders resolve to the same store, proved by a command test
- [ ] #2 Without memory.id every golden tree is byte-identical
- [ ] #3 The floor warning and the settings.yaml refusal have tests
<!-- AC:END -->
