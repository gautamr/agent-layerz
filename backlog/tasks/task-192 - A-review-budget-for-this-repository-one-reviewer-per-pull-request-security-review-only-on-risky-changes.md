---
id: TASK-192
title: >-
  A review budget for this repository: one reviewer per pull request, security
  review only on risky changes
status: To Do
assignee: []
created_date: '2027-01-02T02:43:00Z'
labels:
  - area:docs
dependencies: []
priority: medium
type: chore
ordinal: 365390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner decision, 2027-01-02: review agents are controlled, not run for every small piece of work. On agent-layerz, tasks have had up to four code-review rounds plus two security-review rounds each. The budget: one reviewer round per pull request. security-reviewer runs only when the threat-model skill's triggers apply (repository or layer content read, writes or deletes, subprocesses, hooks, permissions, secrets, the leak guard). Fixes are re-reviewed only when a BLOCKER was found. Board-only and release PRs get no agent review. Change .layer/ (the repo instructions or the reviewer agent overlays), then mise run alz:build. It follows the personal layer's PL-21 budget.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 .layer states the budget; mise run alz:build regenerated AGENTS.md and the agents; alz:check passes
- [ ] #2 CLAUDE.md's maintainer-subagent line and /next-task route reviews by the budget
<!-- AC:END -->
