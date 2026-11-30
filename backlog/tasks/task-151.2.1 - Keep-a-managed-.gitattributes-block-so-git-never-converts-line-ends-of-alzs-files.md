---
id: TASK-151.2.1
title: >-
  Keep a managed .gitattributes block so git never converts line ends of alz's
  files
status: In Progress
assignee: []
created_date: '2026-11-30T09:52:00Z'
updated_date: '2026-11-30T12:43:00Z'
labels:
  - area:spec
  - area:windows
  - needs:owner-approval
milestone: m-9
dependencies: []
parent_task_id: TASK-151.2
priority: high
type: feature
ordinal: 261390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Spec §4.3 'Line ends' and 'The .gitattributes block' (written in TASK-151.2). A build keeps a block of '-text' lines at the end of .gitattributes for .gitattributes, layer.lock, layer.yaml, each in-repo path: layer folder and each generated path; check and diff report it. Plan: TASK-151.2. Out of scope: the cache (sibling task) and the line-ends warning.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [x] #1 A build writes the block of spec 4.3 at the end of .gitattributes in the stated order and keeps every byte outside it (core unit tests and a command test)
- [x] #2 Patterns for paths with a space, *, ?, [, a double quote and a non-ASCII letter are C-quoted, and git check-attr text reports unset for exactly those paths (command test)
- [x] #3 A clone made with git clone -c core.autocrlf=true of a built repository has no carriage return in any file and alz check --skip-identity passes on it (command test; TASK-151.2 AC 2)
- [x] #4 alz check fails with 'error [check] .gitattributes: the agent-layerz block is missing or out of date' when the block is removed or edited, and asks for none when a protected path covers .gitattributes (command test)
- [x] #5 alz diff shows the block change before layer.lock; a marker line ending in CR LF is found and replaced whole in .gitattributes and .gitignore; a passthrough .gitattributes is the error passthrough (tests)
- [ ] #6 CHANGELOG has the user-facing entry and the release is a minor bump (0.3.0)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-11-30: merged in #70 (rebased from #68): commits 4e53c62 (block), 6e27b34 (marker-line fix from the security review) and e0e7331 (this repository's own block). rust:check on the merged commits: 2503 passed. AC #6 waits for the 0.3.0 release.
<!-- SECTION:NOTES:END -->
