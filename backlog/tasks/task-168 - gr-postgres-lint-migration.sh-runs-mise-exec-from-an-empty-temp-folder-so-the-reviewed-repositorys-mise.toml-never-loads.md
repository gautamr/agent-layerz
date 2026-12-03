---
id: TASK-168
title: >-
  gr-postgres lint-migration.sh runs mise exec from an empty temp folder, so the
  reviewed repository's mise.toml never loads
status: To Do
assignee: []
created_date: '2026-12-03T07:23:00Z'
labels:
  - area:personal-layer
  - area:security
dependencies: []
priority: high
ordinal: 302390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Follow-up from TASK-167 (2026-12-03). lint-migration.sh (gr-postgres) runs mise exec from the repository under review, so that repository's mise.toml can load: its tools, env and tasks come from content that is being reviewed and is untrusted. gr-api-design's scripts already run from an empty temporary folder with MISE_CEILING_PATHS set; apply the same fix to lint-migration.sh.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 lint-migration.sh runs mise exec from an empty temporary folder with MISE_CEILING_PATHS set, as gr-api-design's scripts do
- [ ] #2 A test proves a mise.toml in the reviewed repository is not loaded (for example, a planted tool or env value has no effect)
- [ ] #3 Existing tests pass
<!-- AC:END -->
