---
id: TASK-154
title: 'Tailor a skill from a more general layer without forking it: skill overlays'
status: To Do
assignee:
  - '@architect'
created_date: '2026-11-30T11:49:00Z'
labels:
  - area:spec
  - area:skills
milestone: m-3
dependencies: []
priority: high
ordinal: 272390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner goal (2026-11-30): alz should take any agent or skill, including community ones from GitHub or the web, and tailor it to a person, a team or a domain. Agents can already be tailored with overlays (§7.2). Skills are atomic: the most specific layer replaces the whole directory (§7.3, which says skill extension is not supported), and the only workaround is the slot pattern, which the general skill must already provide. So tailoring a community skill today means forking it, and the fork drifts from upstream. Design a skill overlay. For example: add sections or references, replace a named section, or append to the description. Give it merge laws like the other items (docs/algebra.md), and decide how alz keeps the result deterministic and shows provenance in alz explain. Related: TASK-151.9 (remote subfolder sources), TASK-77 (plugins), TASK-28.1 (community skills).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The spec defines the skill overlay, its merge rule and its laws, with property tests planned for each law
- [ ] #2 A proposed decision compares the overlay with forking and with slots, and the owner decides
- [ ] #3 alz explain skill <name> shows the base skill and every overlay that changed it
<!-- AC:END -->
