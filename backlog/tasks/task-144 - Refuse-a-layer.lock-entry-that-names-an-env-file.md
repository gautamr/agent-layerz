---
id: TASK-144
title: Refuse a layer.lock entry that names an env file
status: Done
assignee:
  - '@implementer'
created_date: '2026-11-28T17:19:00Z'
updated_date: '2026-11-29T13:07:00Z'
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
- [x] #1 Reading a lock refuses an entry for which is_env_file holds, with a diagnostic naming the lock and no file value (unit test)
- [x] #2 alz build with such a lock exits with that diagnostic and opens no env file (command test)
- [x] #3 The spec section on layer.lock states the rule (diff)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Before the change, a lock entry for an env file was opened: a build with a lock listing .env (mode 000 in the repository) failed with 'reading .env failed: Permission denied' (command test) and RepoRoot::observe returned that error (io test). Now Lock::parse refuses such a key with LockError::EnvFile (entry number only), observe skips env paths of a lock that was built in memory, and the cached-declaration reader counts the lock as unreadable. Spec §5.3 'Reading the lock' and §10.1 state the rule. Not changed: files in a managed folder are still probed by name, which is a separate path. Checks run: mise run rust:check (exit 0), mise run rust:doc (exit 0).

Merged as 727622b (#61) on 2026-11-29.
<!-- SECTION:NOTES:END -->
