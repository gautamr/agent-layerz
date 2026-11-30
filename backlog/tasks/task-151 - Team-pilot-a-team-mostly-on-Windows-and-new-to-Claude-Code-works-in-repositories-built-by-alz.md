---
id: TASK-151
title: >-
  Team pilot: a team mostly on Windows and new to Claude Code works in
  repositories built by alz
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T09:37:00Z'
labels:
  - area:process
milestone: 'Team pilot: Windows teammates'
dependencies: []
priority: high
ordinal: 252390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A team of about eight people (backend, mobile, web, a designer) will start working with Claude Code in repositories built by alz. Most use Windows and most are new to the Claude Code CLI. It is the first time anyone other than the owner works with alz output, so it is the main field test.

Teammates do not run alz: the generated files are committed, and they run claude. The owner or one lead maintains the layers. Day one therefore depends on the committed output working on native Windows, and on AGENTS.md not telling a teammate's agent to refuse work.

Found on 2026-11-30 (alz 0.2.0): a checkout with core.autocrlf=true, which is Git for Windows' default, fails alz check on every generated file and on layer.lock. The personal layer's commit identity renders a Commits section that tells every agent to stop committing when the identity is not the owner's. The personal layer's hooks need jq and bash, and the guard hooks block Edit and Write when they fail. alz itself builds only for macOS and Linux (TASK-23).

The team layer and the stack skills for mobile and web live in the private hub, not on this board.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A repository built by alz, checked out on native Windows with Git for Windows defaults, passes alz check in CI and works in a teammate's Claude Code session: hooks run, and the agent can commit under the teammate's own identity
- [ ] #2 The teammate guide is published and a teammate new to Claude Code followed it on Windows
<!-- AC:END -->
