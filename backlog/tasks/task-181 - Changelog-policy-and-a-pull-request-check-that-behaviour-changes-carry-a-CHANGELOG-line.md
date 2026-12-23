---
id: TASK-181
title: >-
  Changelog policy, and a pull-request check that behaviour changes carry a
  CHANGELOG line
status: Done
assignee:
  - '@release-engineer'
created_date: '2026-12-23T11:10:00Z'
updated_date: '2026-12-23T18:56:00Z'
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
- [x] #1 CONTRIBUTING states the changelog policy: which changes need a line (behaviour, CLI, output, layer format, security), the Keep a Changelog headings, that each line cites its task or decision, and the citation format
- [x] #2 A pull-request CI job fails when the paths the policy names change and CHANGELOG.md [Unreleased] does not, and passes with a no-changelog label; it uses pull_request with read-only permissions, and mise run workflows:lint passes
- [x] #3 The path rule lives in a script under scripts/release/ with tests for a change that needs a line, one that does not, and the label (test names)
<!-- AC:END -->

## Implementation Plan

<!-- SECTION:PLAN:BEGIN -->
1. Docs checked 2026-12-23: GitHub events reference (pull_request types incl. labeled/unlabeled, default opened/synchronize/reopened, GITHUB_SHA is the merge commit, fork PRs get a read-only token and no secrets), actions/checkout README (fetch-depth, pull-request checkout), re-run docs (a re-run keeps the original GITHUB_SHA/REF, so a label added later needs its own labeled event).
2. scripts/release/check-changelog.sh <base> <head> (POSIX sh): files changed since the merge base; a file counts when it is crates/<crate>/src/**, Cargo.toml or build.rs of a crate other than alz-test-support; fails when one counts and the Unreleased section of CHANGELOG.md is the same at both revisions (blank lines ignored), unless PR_LABELS holds no-changelog. changelog-section.sh gets an optional file argument (backward compatible).
3. scripts/release/test-check-changelog.sh builds throwaway git repos and covers needs-a-line, does-not, and the label; mise task scripts:test runs it and joins rust:ci; rust.yml workflows job runs it.
4. .github/workflows/changelog.yml: pull_request only, types opened, synchronize, reopened, labeled, unlabeled; contents: read; actions pinned by SHA; persist-credentials false; labels and SHAs passed through env, not interpolated; concurrency per pull request.
5. CONTRIBUTING: a Changelog section (which changes, Keep a Changelog headings, citation format kept as the parenthesised form, the check, the label, reader notes for TASK-182 and the ARZ-39 changelog mode).
6. Verify: scripts test, shellcheck, mise run workflows:lint. Leave In Progress for review; no push.
<!-- SECTION:PLAN:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
Slice 1 (0f42ea8): scripts/release/check-changelog.sh and test-check-changelog.sh; changelog-section.sh takes an optional file. sh scripts/release/test-check-changelog.sh: 28 tests, 0 failed (names for AC3: src_change_without_changelog_line_fails, crate_cargo_toml_change_without_line_fails, src_change_with_unreleased_line_passes, release_commit_that_moves_the_unreleased_section_passes, no_changelog_label_passes, no_changelog_label_among_others_passes, another_label_does_not_pass, label_that_only_contains_the_name_does_not_pass, spec_only_change_passes, board_only_change_passes, crate_tests_and_fixtures_only_pass, test_support_crate_passes, plus edge cases). shellcheck 0.11.0 -s sh on the three scripts: no findings.
Slice 2: .github/workflows/changelog.yml (pull_request types opened, synchronize, reopened, labeled, unlabeled; contents: read; checkout pinned by SHA, fetch-depth 0, persist-credentials false; labels and SHAs through env), mise task scripts:test (also in rust:ci), a step in rust.yml's workflows job, CONTRIBUTING Changelog section. actionlint (with shellcheck on PATH) exit 0 and zizmor --pedantic --offline: No findings. Local quirk: mise run workflows:lint itself fails here because the mise shellcheck shim has no version set, so I ran the two commands of the task directly.
Docs used: GitHub events reference (pull_request activity types and defaults, GITHUB_SHA merge commit, fork token), actions/checkout README (fetch-depth), GitHub re-run docs (same GITHUB_SHA and GITHUB_REF on a re-run).
Not provable locally, so AC2 stays unchecked: that the job runs on GitHub, fails on a real pull request without a line, and passes after the no-changelog label is added (needs the label to exist in the repository). No CHANGELOG line: contributor-only change.

Review round (code and security review, no blocker), applied in 4dc5b7d, 39256da and the commit after them: check-changelog.sh takes the label as NO_CHANGELOG=true (no IFS loop), exits 2 on wrong argument count, failing git show, merge-base or changelog-section.sh; the workflow passes HEAD^1 and HEAD^2 of the merge commit and the boolean contains(labels, 'no-changelog'), and also reruns on edited; the weak last test is replaced by 0.6.0 section equality with and without the file argument and release-notes.sh starting with that section; new tests for a base with its own line (merged or not, and as merge-commit parents), an rc bump with and without the label, exact exit codes, a failing changelog-section.sh stub. Results: sh scripts/release/test-check-changelog.sh and mise run scripts:test: 41 tests, 0 failed; the same under /bin/dash: 41 tests, 0 failed. Three mutations of the script (label test -n, drop exit 2 after changelog-section.sh failure, argument count -lt 1) each made the matching tests fail. shellcheck 0.11.0 -s sh: no findings; actionlint exit 0; zizmor --pedantic --offline: no findings. git ls-files -s: check-changelog.sh and test-check-changelog.sh are 100755. mise run alz:build (1 file updated, AGENTS.md, plus layer.lock) and mise run alz:check: check passed, 67 generated files match. CONTRIBUTING now says who creates the label, that rc bumps take it, that root Cargo.toml and Cargo.lock do not trip the check, and that a Cargo.lock-only security fix still needs a Security line. Reviewer memory files that had landed in this worktree were discarded.

GitHub proof (PR #125, merged 2026-12-23 as rebase onto main): the changelog line job ran on pull_request with contents: read and passed; the workflows job (actionlint, zizmor) and the new "Test the release scripts" step passed in CI. The failing case and the no-changelog label are proven only by the 41 script tests, not yet by a real pull request: the label does not exist in the repository yet (the owner creates it, see CONTRIBUTING). Before making the check required, the owner wants one real failing run as well; that is tracked as an owner step, not as this task.
<!-- SECTION:NOTES:END -->

## Final Summary

<!-- SECTION:FINAL_SUMMARY:BEGIN -->
Added the changelog policy (CONTRIBUTING, Changelog) and check-changelog.sh with 41 tests, wired into a pull_request-only, read-only, SHA-pinned changelog workflow, the scripts:test mise task, rust:ci and rust.yml. Files that count: crates/<crate>/src/**, Cargo.toml and build.rs outside alz-test-support. Merged in PR #125; the job passed on GitHub. Owner steps left: create the no-changelog label, and make the check required after a real failing run.
<!-- SECTION:FINAL_SUMMARY:END -->
