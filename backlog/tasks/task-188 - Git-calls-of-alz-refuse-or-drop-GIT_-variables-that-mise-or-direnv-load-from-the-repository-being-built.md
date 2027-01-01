---
id: TASK-188
title: >-
  Git calls of alz refuse or drop GIT_* variables that mise or direnv load from
  the repository being built
status: To Do
assignee: []
created_date: '2027-01-01T20:58:00Z'
labels:
  - security
dependencies: []
priority: medium
type: bug
ordinal: 360390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Found in the TASK-185.3.2 security review (note 9). The history calls, like the §9.4 clone calls, pass GIT_CONFIG_COUNT and GIT_CONFIG_PARAMETERS, GIT_CONFIG_GLOBAL, GIT_TRACE* and GIT_EXEC_PATH through. Under mise or direnv these can come from the repository being built, for example GIT_TRACE=/abs/file makes git append to that file. The threat model treats only XDG_* from such tools this way. Extend that treatment to GIT_* when __MISE_DIFF or DIRENV_DIFF is set, in the spec first, then in alz-core git/environment.rs, with tests. Predates TASK-185.3.2.
<!-- SECTION:DESCRIPTION:END -->
