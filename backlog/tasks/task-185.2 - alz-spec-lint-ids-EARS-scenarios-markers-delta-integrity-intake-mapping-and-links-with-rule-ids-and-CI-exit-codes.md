---
id: TASK-185.2
title: >-
  alz spec lint: ids, EARS, scenarios, markers, delta integrity, intake mapping
  and links, with rule ids and CI exit codes
status: In Progress
assignee:
  - '@implementer'
created_date: '2026-12-25T15:16:00Z'
updated_date: '2026-12-30T12:26:00Z'
labels:
  - area:rust
  - area:cli
dependencies:
  - TASK-185.1
parent_task_id: TASK-185
priority: high
type: feature
ordinal: 342390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A spec gate is only as strict as its check: an agent can declare a spec ready while ids clash, a requirement has no scenario or a clarification marker is left. A deterministic Rust check makes the spec-ready gate mechanical and lets CI enforce it. It reads untrusted repository content, so it needs a security review.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 alz spec lint reads specs, intake files and changes, prints each finding as path:line with its rule id, and exits 0 with no finding, 1 on a finding, 2 on a usage error
- [ ] #2 It reports duplicate or reused ids (removed ids included), a requirement not in EARS form, a requirement without a scenario, a NEEDS CLARIFICATION marker, a MODIFIED or REMOVED delta naming an id that does not exist, an intake item without a source reference or mapped to neither a requirement id nor an open question, and a link that does not resolve inside the repository
- [ ] #3 It reads only through the repository-root capability, never follows a link, bounds file sizes, and writes nothing; a security review finds no blocker
- [ ] #4 Tests written from the spec with generic fixtures cover every rule, and the spec section and CHANGELOG change in the same pull request
<!-- AC:END -->
