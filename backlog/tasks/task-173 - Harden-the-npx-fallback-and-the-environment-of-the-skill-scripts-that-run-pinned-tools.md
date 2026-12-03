---
id: TASK-173
title: >-
  Harden the npx fallback and the environment of the skill scripts that run
  pinned tools
status: To Do
assignee: []
created_date: '2026-12-03T16:06:00Z'
labels:
  - area:personal-layer
  - area:security
dependencies: []
priority: low
ordinal: 307390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Discovered in the TASK-168 security review (N1, N2, N4). npx still walks up from the empty working folder looking for package.json or node_modules; with TMPDIR unset on a shared Linux machine that reaches /tmp, where another user could plant one (the review suggests npx --prefix, unverified). NODE_OPTIONS, NODE_PATH and npm_config_* reach node unchanged; the threat model treats the environment as trusted, so this is hardening. The lint-migration stub test puts /usr/bin on PATH, so a distribution-packaged /usr/bin/mise makes its npx case fail falsely. Applies to lint-migration.sh, api-lint.sh and api-diff.sh alike.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 npx runs with a fixed local prefix in the temporary folder, verified with a planted package.json above it
- [ ] #2 The scripts drop NODE_OPTIONS, NODE_PATH and npm_config_* before running a tool, with a test
- [ ] #3 The stub test builds its PATH from the commands it needs, so a mise in /usr/bin cannot run
<!-- AC:END -->
