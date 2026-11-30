---
id: TASK-151.2.2
title: 'Write git: and github: layers into the cache from their blobs as git2- entries'
status: To Do
assignee: []
created_date: '2026-11-30T09:52:00Z'
labels:
  - area:spec
  - area:windows
  - needs:owner-approval
milestone: m-9
dependencies: []
parent_task_id: TASK-151.2
priority: high
type: feature
ordinal: 262390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Spec §6 (written in TASK-151.2): clone with --no-checkout into a temporary folder, write the entry from ls-tree and cat-file like tree2@ entries, remove the clone. Old git- entries are ignored and fetched again. Plan: TASK-151.2.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A git: layer is written to git2-<hex>@<sha> from its blobs, with modes from the tree, no .git and no temporary clone left (command test)
- [ ] #2 With a global git config that sets core.autocrlf=true, or core.eol=crlf with an in-tree '* text=auto', or a core.attributesFile with '* text eol=crlf', a fresh fetch gives the same entry bytes and the same layer.lock as without (command test; TASK-151.2 AC 3)
- [ ] #3 An existing git- entry is ignored, the layer is fetched again under git2-, and the old entry is not removed (command test)
- [ ] #4 A git step that fails while the tree is read is 'cannot fetch' as spec 6 'A failed fetch' says (command test)
<!-- AC:END -->
