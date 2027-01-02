---
id: TASK-190
title: >-
  spec lint --gate design: require the research, scale path, rollout and
  open-problems sections
status: To Do
assignee: []
created_date: '2027-01-02T02:43:00Z'
labels:
  - area:spec
  - area:rust
milestone: m-6
dependencies: []
priority: high
type: feature
ordinal: 363390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Owner decision, 2027-01-02: every design reads the research that exists and recent sources, plans scale from one user to planet scale, ships behind flags, and names the hard and unsolved parts. The personal layer adds the four design.md sections (PL-29): Prior art and research, Scale path, Rollout and flags, and Hard parts and open problems. alz spec lint --gate design must refuse a design.md without them. Spec first (§9.x design gate), then new SPEC17x rule IDs next to SPEC170 to SPEC175. Check heading presence and that the research section carries at least one link with an access date; judging the content stays with the reviewers. Follows PL-29 so the headings match.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 LAYERING-SPEC states the four required headings and the research-section link rule with new rule IDs; diagnostic_codes and spec_coverage tests pass
- [ ] #2 alz spec lint --change <id> --gate design reports each missing heading, and a research section with no dated link, with its rule ID (command tests)
- [ ] #3 Rule texts name the headings exactly as the personal layer's formats.md spells them
- [ ] #4 CHANGELOG line. rust:check and alz:check pass
<!-- AC:END -->
