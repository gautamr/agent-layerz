---
id: TASK-162
title: >-
  Add a release-notes skill: sprint notes drafted from board, decision and
  commit evidence
status: To Do
assignee: []
created_date: '2026-12-01T05:01:00Z'
updated_date: '2026-12-23T11:10:00Z'
labels:
  - area:personal-layer
dependencies: []
ordinal: 290390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
The owner runs two-week sprints on a Backlog.md board and wants release notes at each sprint close, produced automatically and safe for agents (owner-approved 2026-12-01, filed at another session's request). A generic personal-layer skill, client-neutral because the personal layer is public; a client project adds its own profile on top. References (accessed 2026-12-01): conventionalcommits.org; git-cliff.org; github.com/googleapis/release-please; GitHub docs, Automatically generated release notes; keepachangelog.com.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A deterministic fact-gathering script under the skill takes a sprint window (start and end dates) and outputs JSON: tasks that reached Done in the window, chosen by date with the sprint:N label as extra information only; their final summaries; board decisions recorded in the window; commits per repository with the task IDs they name (Conventional Commits); and each change's state kept distinct: committed, pushed, deployed. Same input gives the same output
- [ ] #2 The agent drafts notes per audience (engineering and owner; API or integration consumers; end users only if a profile asks) from that JSON only, and never invents a change
- [ ] #3 Every line cites a task ID, decision ID or commit; a check script rejects a draft with an uncited line
- [ ] #4 Contract changes get their own section, each marked breaking or not
- [ ] #5 A note never says deployed for a change that is only committed or pushed; nothing is published, tagged or pushed without owner approval
- [ ] #6 A client or repository profile can set the repositories, audiences, where notes are saved, and a changelog tool to reuse per repository (for example git-cliff)
- [ ] #7 The sprint-planning skill's close step points to it, and an eval or test covers the citation check and the deployed rule
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-23: agent-releasez (arz) now does most of this task: facts from a git range, notes per audience, a citation check and the deployed rule. Recommendation, waiting for the owner: rescope this to a thin personal-layer skill that drives arz (facts, prompt, render, check) for sprint notes, or archive it as superseded. See TASK-182.
<!-- SECTION:NOTES:END -->
