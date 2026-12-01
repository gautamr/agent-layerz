---
id: TASK-153.9
title: >-
  Migrate a developer's existing Claude memory into the project store, without
  losing any, before memory.id takes over
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-01T02:16:00Z'
labels:
  - area:spec
  - area:memory
milestone: m-10
dependencies: []
parent_task_id: TASK-153
priority: high
ordinal: 289390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Once a repository sets memory.id, Claude reads auto memory only from the project store (target-facts §19.1). The memory a developer already built up in each account folder is no longer loaded: $CLAUDE_CONFIG_DIR/projects/<key>/memory/, where <key> is the project path with / and . written as -. It is not deleted, just silently ignored, so an existing user who builds the new settings starts cold. Each account folder can hold its own copy for the same repository. New developers have nothing to migrate.

Owner's question, 2026-12-01: how does an existing developer move their memories? The design must cover:
(a) detection: alz doctor and alz build warn when an account folder holds memory files for this repository that the store lacks. Reading names only is already allowed by the account-folder invariant.
(b) a command, for example 'alz memory migrate', run by the person at a terminal like 'alz account allow'. It must have a dry run first; read the repository's key folder in every account folder, read-only; copy into the store; never overwrite; keep identical files once; merge the MEMORY.md indexes; report conflicts, with the source path recorded in each file's frontmatter; take a backup; and never delete the originals.
(c) the invariant change it needs. Reading account folder contents, and writing the store outside the repository, are both forbidden today (§9.1, AGENTS.md invariants), so this needs an owner decision.
(d) how it fits the memory provider contract (TASK-153.7, decision-47 (g)).
(e) the manual procedure to document until the command exists.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A decision records the migration design and the invariant change, and the owner accepts it
- [ ] #2 alz doctor reports memory files in any account folder for this repository that the project store does not hold, reading names only
- [ ] #3 The migrate command's dry run lists every file it would copy, merge or skip; the real run loses no file, overwrites nothing, keeps a backup, and a test proves each of these
- [ ] #4 The README's Project memory section says to migrate before setting memory.id in a repository with existing memory
<!-- AC:END -->
