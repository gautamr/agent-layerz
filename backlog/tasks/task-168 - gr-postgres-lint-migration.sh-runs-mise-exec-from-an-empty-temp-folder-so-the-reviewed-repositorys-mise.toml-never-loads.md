---
id: TASK-168
title: >-
  gr-postgres lint-migration.sh runs mise exec from an empty temp folder, so the
  reviewed repository's mise.toml never loads
status: In Progress
assignee:
  - '@claude'
created_date: '2026-12-03T07:23:00Z'
updated_date: '2026-12-03T16:06:00Z'
labels:
  - area:personal-layer
  - area:security
  - owner:human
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
- [x] #1 lint-migration.sh runs mise exec from an empty temporary folder with MISE_CEILING_PATHS set, as gr-api-design's scripts do
- [x] #2 A test proves a mise.toml in the reviewed repository is not loaded (for example, a planted tool or env value has no effect)
- [x] #3 Existing tests pass
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Test first in the personal layer (tests/lint-migration.test.sh): a stub mise and a stub npx on PATH record their working folder, MISE_CEILING_PATHS and arguments, so CI proves without network that the tool runs from an empty temporary folder with the ceiling set and absolute file paths. A live part (GR_PG_TEST_LIVE=1, real mise) plants a trusted mise.toml whose env template touches a file, and a .squawk.toml that excludes the rule a fixture breaks; both must have no effect. Confirm the tests fail on the current script.
2. Fix lint-migration.sh as api-lint.sh does: resolve each file to an absolute path, make an empty temp folder removed on exit, cd into it, run mise exec with MISE_CEILING_PATHS set to it; npx runs from the same folder, so a project .npmrc is not read either. No exec, so the trap removes the folder.
3. Update the script header, SKILL.md version (patch) and CHANGELOG Unreleased; shellcheck and all tests; fresh-context security review.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
2026-12-03, built in agent-layerz-personal on branch fix/lint-migration-empty-folder (not pushed; it starts from local main, which holds the unpushed TASK-167 commits, so push main first):
- 3da566a: squawk runs from an empty temporary folder with MISE_CEILING_PATHS set to it and an empty --config (a planted .squawk.toml had hidden a finding too). gr-postgres 1.1.1, CHANGELOG Security entry.
- 00dd55a: shellcheck findings in pg-readonly.test.sh and the two hook traps that kept the layer's main CI red since 66f6842 (v0.6.0 and v0.6.1 were tagged on red CI). No behaviour change.
- 2f7dc2e: fresh-context security review (no blocker) found S1 squawk-ignore comments still switched rules off, S3 squawk reads a path as a glob (a[1].sql linted a decoy), S4 the live test did not prove the ceiling. Now squawk lints copies with ignores made inert (lines named for the review), each in its own folder; links and glob names refused; mktemp gets a template (macOS ignores TMPDIR otherwise) and the live test puts the temporary folder inside the repository.
Evidence: tests/lint-migration.test.sh 37 passed without network, 41 with GR_PG_TEST_LIVE=1; all 13 first-round checks failed on the old script; removing the ceiling, the neutralising or the glob refusal each fails the tests (mutation runs). shellcheck 0.11.0 clean on hooks, tests and skill scripts; every tests/*.test.sh passes (the database part of pg-readonly needs GR_PG_TEST_URL and was not run); alz lint ok.
Follow-ups: TASK-172 (S2, paths outside the repository), TASK-173 (N1, N2, N4 hardening).
Waiting for the owner: review and push the branch, then release personal v0.7.0.
<!-- SECTION:NOTES:END -->
