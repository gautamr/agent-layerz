---
id: TASK-180.3
title: >-
  alz check docs: the repo-role rules, path:line findings with rule IDs, and the
  allow-list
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
  - TASK-180.2
parent_task_id: TASK-180
priority: high
type: feature
ordinal: 333390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
In repo role a repository keeps only final-state docs; history, evidence and raw sources belong on the hub. This is the standalone command; running it inside alz check is a later subtask. The check reads untrusted files, so it needs a security review.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 In repo role, alz check docs reports, each under its spec rule ID: a backlog/ folder; history narration (lines naming a task by a declared ID pattern, "moved by" lines, changelog or history sections); evidence or audit folders; raw sources (chat exports, PDFs, images) outside the ignored sources folder; docs with missing or invalid front matter. Each rule has a test that fails on a bad fixture and passes on a clean one (test names)
- [ ] #2 A pointer to a decision or story by one ID (for example "See decision-12") does not count as narration, with a test (test name)
- [ ] #3 Each finding prints as path:line, rule ID and message, sorted by path then line and byte-identical across runs; the command exits with the spec's non-zero code on any finding and 0 on none (test names)
- [ ] #4 An allow-listed file is not reported for the rules its entry covers, and an entry that matches no file is handled as the spec says, with tests (test names)
- [ ] #5 The check reads only inside the repository root through alz-io, follows no link out of it, writes nothing and applies the spec's read limits; a security review finds no open issue (review notes)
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

decision-55 (proposed) and spec §9.5 define the repo-role rules DOC101 to DOC108 and DOC901 to DOC903, the finding line and the allow-list; §10.3 "alz check docs" the output and exit codes. The code docs joins the §10.1 table with this task and its test (diagnostic_codes guard).

---
<!-- COMMENTS:END -->
