---
id: TASK-153
title: Project memory and seamless handoff that survive an account or tool switch
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T11:48:00Z'
labels:
  - area:spec
  - area:memory
milestone: m-10
dependencies:
  - TASK-44
  - TASK-45
  - TASK-46
  - TASK-47
  - TASK-49
priority: high
ordinal: 270390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner goal (2026-11-30, marked important): memory and handoff are per project, never per account, so a developer can switch Claude accounts, or tools, without losing context. Today the main session's auto memory lives in the account folder (~/.claude-<account>/projects/<key>/memory/). The owner's machine shares it across accounts only through hand-made symlinks of projects/, outside alz, and those links also put every client's memory in one folder (TASK-45). Only role agents with memory: project write into the repository (.claude/agent-memory/).

Handoff must be seamless: it must work even when the developer forgot to run /handoff. Session hooks such as SessionEnd, PreCompact, Stop and SessionStart may capture and restore it, or the next session may recover the last one.

A design review (2026-11-21) of a cross-tool memory store named seven problems, which this epic answers or explicitly defers:
1. memory split across accounts and tools;
2. personal notes leaking into shared repositories;
3. clients mixing;
4. secrets in memory;
5. context that only grows;
6. no handoff;
7. parallel agents colliding on checkout, ports and databases.
The same review also covered migrating existing memory with a review inbox, digesting transcripts into candidate notes, and curating and forgetting with a backup. Not everything is built now, but the architecture must let each of them be added later without reworking it.

Existing pieces: TASK-44 (autoMemoryDirectory), TASK-45 (client separation), TASK-46 (promote a lesson into a layer through review), TASK-47 (secret scan of memory), TASK-49 (/handoff), TASK-28 (Agent Lens shows memory).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 An accepted decision fixes the memory architecture: where project memory lives (personal and local, team and committed, or both), how each target is wired to it, how clients stay apart, and the extension points for the seven problems and the migration, digest and curate features
- [ ] #2 A developer switches Claude accounts in a repository and the next session has the same memory and the latest handoff, proved by a command or smoke test
- [ ] #3 A session that ends without /handoff still leaves a handoff that the next session loads
- [ ] #4 alz ls or alz doctor shows which memory folder and which handoff a session in this repository uses
<!-- AC:END -->
