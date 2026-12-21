---
id: TASK-180.4
title: >-
  alz check docs: the hub-role rule that the sources folder is ignored apart
  from its manifest and checksums
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-21T14:14:00Z'
labels:
  - area:rust
  - area:cli
  - area:security
milestone: m-6
dependencies:
  - TASK-180.3
parent_task_id: TASK-180
priority: high
type: feature
ordinal: 334390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
A hub keeps raw sources (chat exports, PDFs, call notes) out of git: only the sources manifest and its checksums file are tracked. The distill-sources skill of the personal layer relies on this rule.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In hub role, alz check docs fails, under the spec's rule IDs, when a file in the sources folder other than the manifest and the checksums file is tracked or not ignored, and when the manifest or the checksums file is ignored, with a test each (test names)
- [ ] #2 The repo-role rules do not run in hub role, with a test (test name)
- [ ] #3 Ignore status is decided as the decision says, and a security review covers it (review notes)
<!-- AC:END -->
