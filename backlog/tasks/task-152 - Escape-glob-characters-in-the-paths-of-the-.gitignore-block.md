---
id: TASK-152
title: Escape glob characters in the paths of the .gitignore block
status: To Do
assignee: []
created_date: '2026-11-30T09:52:00Z'
labels:
  - discovered
  - area:spec
milestone: m-9
dependencies: []
priority: low
ordinal: 264390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in TASK-151.2: the .gitignore block writes '/<path>' unescaped, so a generated path holding *, ? or [ also ignores other files, and a trailing space is trimmed. Use the escaping rule of the .gitattributes block (spec 4.3).
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 A generated path holding *, ?, [ or a trailing space is listed so that git check-ignore matches only that path (command test)
<!-- AC:END -->
