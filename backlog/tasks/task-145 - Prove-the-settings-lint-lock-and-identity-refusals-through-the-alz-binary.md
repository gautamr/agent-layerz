---
id: TASK-145
title: Prove the settings, lint, lock and identity refusals through the alz binary
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-28T17:19:00Z'
labels:
  - area:rust
  - area:testing
milestone: m-7
dependencies: []
priority: high
type: task
ordinal: 246390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Command tests in crates/alz/tests/ for refusals that today have unit tests only, and spec §13 item 29 brought in line with §7.9's open target ids.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz build refuses a settings.yaml whose top-level key is not a target id, writing no .claude/settings.json (command test)
- [ ] #2 alz lint refuses Codex keys that duplicate a first-class item below the top level, and profile and profiles (command test)
- [ ] #3 alz build leaves an unmarked lock-listed file with a different hash unchanged (command test)
- [ ] #4 The identity step refuses a .git or .git/config that is a symbolic link (command test, or the existing one named)
- [ ] #5 Spec §13 item 29 matches §7.9 on which top-level settings keys are accepted (diff)
<!-- AC:END -->
