---
id: TASK-171
title: Agents accept a metadata map (owner, version, reviewed) that lint checks
status: To Do
assignee: []
created_date: '2026-12-03T14:35:00Z'
updated_date: '2026-12-03T14:35:00Z'
labels:
  - area:spec
  - area:rust
  - area:merge
dependencies: []
priority: medium
type: task
ordinal: 305390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Skills carry metadata (owner, layer, version, reviewed) in SKILL.md, because SKILL.md's other frontmatter is not checked (spec §7.2, line on SKILL.md). Agent frontmatter uses the neutral schema of §7.2, where an unknown field is an error, so 'alz lint --layer .' on a layer whose agent declares metadata fails with: unknown field 'metadata'. Layers that version and review their agents the way they do their skills cannot do so today; the personal layer's task to add it waits for this. To decide in the plan: whether metadata is rendered into the target's agent file or kept out of it (keeping it out avoids relying on how a target treats an unknown key, unless docs/target-facts.md records it), which value types are allowed (a flat map of strings, like SKILL.md metadata), and how an overlay treats it (most specific value wins per key, as scalars do).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 docs/LAYERING-SPEC.md §7.2 defines an optional metadata field on agents and on agent overlays: allowed types, merge rule, and whether it is rendered (diff)
- [ ] #2 alz lint accepts an agent with a flat string map in metadata and rejects a nested or non-string value, with a test for each (test names)
- [ ] #3 alz build output for every existing fixture is byte-identical, and a fixture with agent metadata renders as the spec says (test name)
- [ ] #4 CHANGELOG Unreleased has a line for the new field (diff)
<!-- AC:END -->
