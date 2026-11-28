---
id: TASK-144
title: Refuse a layer.lock entry that names an env file
status: To Do
assignee:
  - '@implementer'
created_date: '2026-11-28T17:19:00Z'
labels:
  - area:security
  - area:rust
milestone: m-7
dependencies: []
priority: high
type: task
ordinal: 245390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The directory scan never opens a .env file and the spec says their contents are never read; reading a lock must hold to the same rule, so no env file is opened through a lock path.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 Reading a lock refuses an entry for which is_env_file holds, with a diagnostic naming the lock and no file value (unit test)
- [ ] #2 alz build with such a lock exits with that diagnostic and opens no env file (command test)
- [ ] #3 The spec section on layer.lock states the rule (diff)
<!-- AC:END -->
