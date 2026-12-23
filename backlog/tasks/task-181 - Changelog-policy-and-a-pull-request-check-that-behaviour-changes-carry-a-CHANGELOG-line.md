---
id: TASK-181
title: >-
  Changelog policy, and a pull-request check that behaviour changes carry a
  CHANGELOG line
status: To Do
assignee:
  - '@release-engineer'
created_date: '2026-12-23T11:10:00Z'
labels:
  - area:release
  - area:ci
  - area:docs
milestone: m-2
dependencies: []
priority: high
type: chore
ordinal: 337390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
CHANGELOG.md is the one home for user-facing changes: release-notes.sh turns its section into the GitHub release body. Lines are written by hand per pull request, and nothing checks that a behaviour change got one, or that a line names its task or decision. The owner wants release notes and the changelog done cleanly (2026-12-23); this is the first part. Plan reviewed by the owner on 2026-12-23: CHANGELOG.md is not generated (lines are written for users, not copied from commit subjects).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 CONTRIBUTING states the changelog policy: which changes need a line (behaviour, CLI, output, layer format, security), the Keep a Changelog headings, that each line cites its task or decision, and the citation format
- [ ] #2 A pull-request CI job fails when the paths the policy names change and CHANGELOG.md [Unreleased] does not, and passes with a no-changelog label; it uses pull_request with read-only permissions, and mise run workflows:lint passes
- [ ] #3 The path rule lives in a script under scripts/release/ with tests for a change that needs a line, one that does not, and the label (test names)
<!-- AC:END -->
