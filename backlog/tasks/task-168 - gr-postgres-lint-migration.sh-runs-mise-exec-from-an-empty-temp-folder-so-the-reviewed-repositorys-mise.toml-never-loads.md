---
id: TASK-168
title: >-
  gr-postgres lint-migration.sh runs mise exec from an empty temp folder, so the
  reviewed repository's mise.toml never loads
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-03T07:23:00Z'
updated_date: '2026-12-03T15:51:00Z'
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

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Test first in the personal layer (tests/lint-migration.test.sh): a stub mise and a stub npx on PATH record their working folder, MISE_CEILING_PATHS and arguments, so CI proves without network that the tool runs from an empty temporary folder with the ceiling set and absolute file paths. A live part (GR_PG_TEST_LIVE=1, real mise) plants a trusted mise.toml whose env template touches a file, and a .squawk.toml that excludes the rule a fixture breaks; both must have no effect. Confirm the tests fail on the current script.
2. Fix lint-migration.sh as api-lint.sh does: resolve each file to an absolute path, make an empty temp folder removed on exit, cd into it, run mise exec with MISE_CEILING_PATHS set to it; npx runs from the same folder, so a project .npmrc is not read either. No exec, so the trap removes the folder.
3. Update the script header, SKILL.md version (patch) and CHANGELOG Unreleased; shellcheck and all tests; fresh-context security review.
<!-- SECTION:PLAN:END -->
