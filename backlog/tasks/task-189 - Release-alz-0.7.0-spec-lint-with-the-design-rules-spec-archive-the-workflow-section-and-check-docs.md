---
id: TASK-189
title: >-
  Release alz 0.7.0: spec lint with the design rules, spec archive, the workflow
  section and check docs
status: In Progress
assignee:
  - '@release-engineer'
created_date: '2027-01-01T21:37:00Z'
labels:
  - area:release
dependencies: []
priority: high
type: chore
ordinal: 361390
---

## Description

<!-- SECTION:DESCRIPTION:BEGIN -->
Interim release 0.7.0 of alz (and alz-core and alz-io 0.6.0), dated 2027-01-02, carrying what main has since v0.6.0: alz spec lint with the design rules, alz spec archive, the workflow section with the eight gates, alz check docs, the docs section and the Linux packages. Published only by CI from the owner's tag. Follows the shape of the 0.6.0 release commit. TASK-185.12 stays open: it needs alz spec trace, the contract delta check and the workflow hooks, which come in a later release.
<!-- SECTION:DESCRIPTION:END -->

## Acceptance Criteria
<!-- AC:BEGIN -->
- [ ] #1 The version of crates/alz is 0.7.0, alz-core and alz-io are 0.6.0 with every workspace requirement on them updated, alz-adapter and alz-target-claude keep their versions, and Cargo.lock matches (diff, cargo build --locked, alz --version)
- [ ] #2 CHANGELOG.md has a dated 0.7.0 section under an empty Unreleased with the compare links fixed, and it lists what each spec rule range and each docs rule blocks and says that spec trace, the contract check and the workflow hooks come later (diff)
- [ ] #3 CI is green on the release pull request, including the release workflow's dry run of the four builds, the packages and the crates job (CI run)
<!-- AC:END -->

## Implementation Notes

<!-- SECTION:NOTES:BEGIN -->
TASK-185.12 stays open for alz spec trace, the contract delta check and the workflow hooks; this is an interim release. The owner pushes the tag v0.7.0 after the pull request merges and approves the release environment twice.
<!-- SECTION:NOTES:END -->
