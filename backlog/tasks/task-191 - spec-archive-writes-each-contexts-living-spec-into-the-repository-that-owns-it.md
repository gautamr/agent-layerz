---
id: TASK-191
title: >-
  spec archive writes each context's living spec into the repository that owns
  it
status: To Do
assignee:
  - '@architect'
created_date: '2027-01-02T02:43:00Z'
labels:
  - area:spec
  - area:rust
  - area:cli
milestone: m-6
dependencies: []
priority: high
type: feature
ordinal: 364390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner decision, 2027-01-02, in a client-hub session: repositories hold the final docs, and the hub holds intake, changes, scenarios and review records (the personal layer's PL-33). Today alz spec archive rewrites spec.md and architecture.md inside the hub's specs/ (LAYERING-SPEC §9.6 "Archive"). The living files must go to the repository that owns each context, with created, updated and version front matter. That widens the one invariant exception in AGENTS.md ("alz spec archive rewrites spec.md and architecture.md inside specs/") to another repository's root. The architect plans it first: the layer.yaml key that maps a context to its owning repository and folder, how the sibling root is opened and checked (untrusted content, the repository-root capability, the same lock and re-check protocol), what the archive does when the sibling is dirty or absent, and a proposed decision. Security review required.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A plan and a proposed decision cover the mapping key, the sibling-root capability, the lock, refusals, and migrating a hub whose living specs are in specs/; the owner approves them
- [ ] #2 LAYERING-SPEC §4.3, §9.6 and the AGENTS.md invariant state the widened exception in the same PR as the behaviour
- [ ] #3 alz spec archive writes the living files into the mapped sibling repository, bumps version and updated, and refuses on any finding with the diff printed first (command tests)
- [ ] #4 security-reviewer reports no BLOCKER. CHANGELOG line. rust:check and alz:check pass
<!-- AC:END -->
