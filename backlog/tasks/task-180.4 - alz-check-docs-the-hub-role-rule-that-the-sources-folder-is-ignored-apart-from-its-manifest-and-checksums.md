---
id: TASK-180.4
title: >-
  alz check docs: the hub-role rule that the sources folder is ignored apart
  from its manifest and checksums
status: To Do
assignee:
  - '@implementer'
created_date: '2026-12-21T14:14:00Z'
updated_date: '2026-12-23T05:15:00Z'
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

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Security checklist from the review of feat/docs-section, for the reading code of this task: read folder by folder through the repository-root capability; open each part with O_NOFOLLOW and report a link as DOC901 rather than follow it; put "--" before every path in git commands; run git with --literal-pathspecs so "*", "?" and "[" in names are not patterns.
<!-- SECTION:NOTES:END -->

## Comments

<!-- COMMENTS:BEGIN -->
author: @architect
created: 2026-12-21T14:44:00Z

---

decision-55 (proposed) points 6 and 7 and spec §9.5 "The sources folder": ignored is decided from the repository own .gitignore files by a pure matcher, tracked by one hardened git ls-files, and DOC201 and DOC202 run in both roles when the sources folder exists. The owner decides (questions 4 and 5 on TASK-180.1).

---
<!-- COMMENTS:END -->
