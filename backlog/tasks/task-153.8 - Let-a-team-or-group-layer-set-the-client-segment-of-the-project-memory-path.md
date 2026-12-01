---
id: TASK-153.8
title: Let a team or group layer set the client segment of the project memory path
status: To Do
assignee:
  - '@architect'
created_date: '2026-12-01T02:09:00Z'
labels:
  - area:spec
  - area:memory
milestone: m-10
dependencies: []
parent_task_id: TASK-153
priority: medium
ordinal: 289390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The project memory store is ~/.local/share/agent-layerz/memory/<client>/<id>/ (spec §7.14, decision-47), where <client> is the name of the stack's private kind: client layer outside the repository, or _ when there is none. A team's repositories that stack a kind: team layer, and no client layer, therefore all land under _/, next to every other client's team repositories. Two clients with a repository of the same memory.id would share one store, which is the mixing decision-47 exists to prevent. Seen on 2026-12-01 in a scratch build of a team repository: memory/_/<id>/. The workaround today is a memory.id that is unique across clients, such as one with a client prefix.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The spec says which layer supplies the client segment when the stack has a team or group layer but no client layer (for example a memory.client or scope field, or the most specific private layer outside the repository), and a test proves two such stacks with the same memory.id get different stores
- [ ] #2 Existing stacks with a kind: client layer, or none, keep their store paths byte for byte
<!-- AC:END -->
